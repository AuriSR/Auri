//! One connection: a task that reads the client's frames and writes the
//! helper's, so that the loop never waits for a client.
//!
//! What goes each way is bounded. What the client says waits in a queue of
//! fixed length that all connections share, and a client that says more
//! than the loop takes in is simply not read meanwhile. What the helper
//! says waits in a queue of fixed length too, and a client that lets it
//! fill up is closed: the helper keeps nothing for a client that does not
//! read.

use crate::admission::Peer;
use crate::core::ConnId;
use auri_inputd_proto::{ClientMessage, Frames, HelperMessage};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// The messages that may wait to be written to one client. A client that
/// reads is never more than a few behind.
const FRAMES_WAITING: usize = 512;
/// The time one message may take to be written.
const WRITE_TIME: Duration = Duration::from_secs(2);
/// The time a closed connection is kept to let the client read the goodbye.
const LINGER: Duration = Duration::from_millis(500);

/// What a connection tells the loop.
#[derive(Debug)]
pub(super) enum Heard {
    /// The client said something.
    Message(ConnId, ClientMessage),
    /// The client sent what is no message. Nothing more is read from it.
    Malformed(ConnId),
    /// The connection is over.
    Gone(ConnId),
}

/// The loop's end of a connection.
pub(super) struct Connection {
    peer: Peer,
    frames: mpsc::Sender<Vec<u8>>,
    task: JoinHandle<()>,
}

impl Connection {
    pub(super) fn start(conn: ConnId, peer: Peer, stream: UnixStream, tell: mpsc::Sender<Heard>) -> Connection {
        let (frames, waiting) = mpsc::channel(FRAMES_WAITING);
        let task = tokio::spawn(serve(conn, stream, tell, waiting));
        Connection { peer, frames, task }
    }

    pub(super) fn peer(&self) -> Peer {
        self.peer
    }

    /// Queues a message for the client. `false`: the queue is full, the
    /// client does not read.
    pub(super) fn send(&self, message: &HelperMessage) -> bool {
        // A connection that has just ended says so itself: that is no
        // reason to close it a second time.
        !matches!(self.frames.try_send(message.encode()), Err(mpsc::error::TrySendError::Full(_)))
    }

    /// Ends the connection once what was queued for it is written.
    pub(super) fn close(self) -> JoinHandle<()> {
        self.task
    }

    /// Ends the connection now.
    pub(super) fn cut(self) {
        self.task.abort();
    }
}

async fn serve(conn: ConnId, stream: UnixStream, tell: mpsc::Sender<Heard>, mut waiting: mpsc::Receiver<Vec<u8>>) {
    let (mut read, mut write) = stream.into_split();
    let mut frames = Frames::default();
    let mut buffer = [0u8; 512];
    let mut reading = true;
    'open: loop {
        tokio::select! {
            got = read.read(&mut buffer), if reading => {
                let Ok(n @ 1..) = got else {
                    let _ = tell.send(Heard::Gone(conn)).await;
                    return;
                };
                frames.push(&buffer[..n]);
                while let Some(frame) = frames.next_frame() {
                    match frame.and_then(|frame| ClientMessage::decode(&frame)) {
                        Ok(message) => {
                            if tell.send(Heard::Message(conn, message)).await.is_err() {
                                return;
                            }
                        }
                        Err(_) => {
                            // The loop answers with a goodbye; until then
                            // the rest of what the client sent stays unread.
                            let _ = tell.send(Heard::Malformed(conn)).await;
                            reading = false;
                            continue 'open;
                        }
                    }
                }
            }
            frame = waiting.recv() => match frame {
                Some(frame) => {
                    if !matches!(tokio::time::timeout(WRITE_TIME, write.write_all(&frame)).await, Ok(Ok(()))) {
                        let _ = tell.send(Heard::Gone(conn)).await;
                        return;
                    }
                }
                // The loop closed the connection, and all it had to say is
                // written.
                None => break,
            },
        }
    }
    // The client is given a moment to read the goodbye: a socket that is
    // closed with something unread in it is reset, and the reset may be
    // all the client sees.
    let _ = write.shutdown().await;
    let unread = async { while matches!(read.read(&mut buffer).await, Ok(1..)) {} };
    let _ = tokio::time::timeout(LINGER, unread).await;
}
