//! A link to a program that reads others for Auri: the host of a Wine
//! prefix (`wine_access.rs`), the agent in a Java program
//! (`java_access.rs`). Questions go out numbered, answers come back by
//! their number, and what the other end tells by itself comes in between.

use std::collections::BTreeMap;
use std::future::Future;
use std::io::{Error, ErrorKind, Result};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite};
use tokio::sync::{mpsc, oneshot};

/// How a question was answered: its outcome (0: answered), and what was answered.
pub(crate) type Answer = (u8, Vec<u8>);

/// What the other end is asked.
pub(crate) struct Question {
    /// What goes after the question's number.
    pub body: Vec<u8>,
    pub answer: oneshot::Sender<Answer>,
}

/// The questions of a link, in the order they are asked.
pub(crate) trait Questions {
    /// The next one; `None` once there will be none.
    fn next(&mut self) -> impl Future<Output = Option<Question>> + Send;
}

impl Questions for mpsc::UnboundedReceiver<Question> {
    fn next(&mut self) -> impl Future<Output = Option<Question>> + Send {
        self.recv()
    }
}

impl Questions for mpsc::Receiver<Question> {
    fn next(&mut self) -> impl Future<Output = Option<Question>> + Send {
        self.recv()
    }
}

/// What a link is served with.
pub(crate) struct Terms {
    /// The longest frame taken.
    pub longest: usize,
    /// How much is read at once.
    pub chunk: usize,
    /// How long the other end may take to take in a question, when that is bounded.
    pub patience: Option<Duration>,
}

/// Send the questions asked, hand each answer to who asked, and give what the
/// other end tells to `told`, until the link ends: why it did.
pub(crate) async fn pump<R, W>(read: &mut R, write: &mut W, terms: Terms, asked: &mut impl Questions, told: impl Fn(&[u8])) -> Error
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut waiting: BTreeMap<u32, oneshot::Sender<Answer>> = BTreeMap::new();
    let mut id: u32 = 0;
    // Read as it comes (a read is given up whole when a question is sent meanwhile), cut into frames.
    let mut got: Vec<u8> = Vec::new();
    let mut chunk = vec![0u8; terms.chunk];
    loop {
        tokio::select! {
            read_now = read.read(&mut chunk) => {
                match read_now {
                    Ok(0) => return ErrorKind::UnexpectedEof.into(),
                    Ok(n) => got.extend_from_slice(&chunk[..n]),
                    Err(e) => return e,
                }
                loop {
                    let (kind, body) = match frame(&mut got, terms.longest) {
                        Ok(Some(frame)) => frame,
                        Ok(None) => break,
                        Err(e) => return e,
                    };
                    match (kind, body.as_slice()) {
                        (b'E', body) => told(body),
                        (b'r', [a, b, c, d, outcome, answered @ ..]) => {
                            if let Some(answer) = waiting.remove(&u32::from_le_bytes([*a, *b, *c, *d])) {
                                let _ = answer.send((*outcome, answered.to_vec()));
                            }
                        }
                        _ => {}
                    }
                }
            }
            question = asked.next() => {
                let Some(Question { body, answer }) = question else { return ErrorKind::BrokenPipe.into() };
                id = id.wrapping_add(1);
                let mut numbered = Vec::with_capacity(4 + body.len());
                numbered.extend_from_slice(&id.to_le_bytes());
                numbered.extend_from_slice(&body);
                // Answers that will never come (their asker gave up) are not kept for ever.
                waiting.retain(|_, answer| !answer.is_closed());
                waiting.insert(id, answer);
                let written = crate::wine::write_frame(write, b'R', &numbered);
                let written = match terms.patience {
                    // One that takes nothing in is stopped: its link ends.
                    Some(patience) => tokio::time::timeout(patience, written).await.unwrap_or_else(|_| Err(ErrorKind::TimedOut.into())),
                    None => written.await,
                };
                if let Err(e) = written {
                    return e;
                }
            }
        }
    }
}

/// The first whole frame of what was read, taken out of it: its kind and
/// what it holds. `None`: it has not all come yet.
pub(crate) fn frame(got: &mut Vec<u8>, longest: usize) -> Result<Option<(u8, Vec<u8>)>> {
    let Some(head) = got.get(..5) else { return Ok(None) };
    let length = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if length > longest {
        return Err(ErrorKind::InvalidData.into());
    }
    if got.len() < 5 + length {
        return Ok(None);
    }
    let kind = got[0];
    let body = got[5..5 + length].to_vec();
    got.drain(..5 + length);
    Ok(Some((kind, body)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use tokio::io::AsyncWriteExt;

    fn framed(kind: u8, body: &[u8]) -> Vec<u8> {
        let mut out = vec![kind];
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn frames_are_cut_from_what_was_read() {
        let mut got = [framed(b'E', &[1, 2, 3]), framed(b'r', &[9])[..3].to_vec()].concat();
        assert_eq!(frame(&mut got, 10).unwrap(), Some((b'E', vec![1, 2, 3])));
        assert_eq!(frame(&mut got, 10).unwrap(), None, "the rest has not come yet");
        assert_eq!(got.len(), 3);
        assert!(frame(&mut framed(b'E', &[0; 11]), 10).is_err(), "longer than any frame is");
    }

    #[tokio::test]
    async fn answers_reach_who_asked_whatever_comes_between_them() {
        let (ours, theirs) = tokio::io::duplex(4096);
        let (mut read, mut write) = tokio::io::split(ours);
        let (questions, mut asked) = mpsc::unbounded_channel::<Question>();
        let events = Mutex::new(Vec::new());
        let terms = Terms { longest: 100, chunk: 8, patience: Some(Duration::from_secs(5)) };
        let other_end = async move {
            let (mut read, mut write) = tokio::io::split(theirs);
            let mut asked = Vec::new();
            for body in [b"one", b"two"] {
                let (answer, answered) = oneshot::channel();
                questions.send(Question { body: body.to_vec(), answer }).ok().unwrap();
                let (kind, question) = crate::wine::read_frame_of(&mut read, 100).await.unwrap();
                assert_eq!((kind, &question[4..]), (b'R', &body[..]));
                asked.push((question[..4].to_vec(), answered));
            }
            // The second is answered first, after something it told by itself.
            write.write_all(&framed(b'E', b"news")).await.unwrap();
            for (n, (number, answered)) in asked.into_iter().enumerate().rev() {
                write.write_all(&framed(b'r', &[&number[..], &[n as u8], &b"yes"[..]].concat())).await.unwrap();
                assert_eq!(answered.await.unwrap(), (n as u8, b"yes".to_vec()));
            }
        };
        let (ended, ()) = tokio::join!(pump(&mut read, &mut write, terms, &mut asked, |e| events.lock().unwrap().push(e.to_vec())), other_end);
        assert!(matches!(ended.kind(), ErrorKind::UnexpectedEof | ErrorKind::BrokenPipe), "{ended}");
        assert_eq!(*events.lock().unwrap(), [b"news".to_vec()]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_program_that_takes_no_question_in_loses_its_link() {
        let (ours, _theirs) = tokio::io::duplex(4);
        let (mut read, mut write) = tokio::io::split(ours);
        let (questions, mut asked) = mpsc::unbounded_channel::<Question>();
        questions.send(Question { body: vec![0; 50], answer: oneshot::channel().0 }).ok().unwrap();
        let terms = Terms { longest: 100, chunk: 8, patience: Some(Duration::from_secs(1)) };
        assert_eq!(pump(&mut read, &mut write, terms, &mut asked, |_| {}).await.kind(), ErrorKind::TimedOut);
    }
}
