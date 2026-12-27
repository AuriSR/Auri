//! Reading a stream as lines ended by a newline, none longer than a limit.

use tokio::io::{AsyncRead, AsyncReadExt};

/// What reading a line came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Read {
    Line(Vec<u8>),
    /// The other end closed the connection.
    Closed,
    /// A line longer than the limit: the connection is not to be read on.
    TooLong,
}

/// Lines of a stream, read as they come.
pub struct Lines<R> {
    inner: R,
    buffer: Vec<u8>,
    /// How much of the buffer is known to hold no newline: a long line is searched once, not per read.
    searched: usize,
}

impl<R: AsyncRead + Unpin> Lines<R> {
    pub fn new(inner: R) -> Self {
        Lines { inner, buffer: Vec::new(), searched: 0 }
    }

    /// The next line, without its newline. An empty line is passed by.
    pub async fn next(&mut self, limit: usize) -> std::io::Result<Read> {
        let mut chunk = [0u8; 16 * 1024];
        loop {
            if let Some(found) = self.buffer[self.searched..].iter().position(|b| *b == b'\n') {
                let end = self.searched + found;
                self.searched = 0;
                let line: Vec<u8> = self.buffer.drain(..=end).take(end).collect();
                if line.len() > limit {
                    return Ok(Read::TooLong);
                }
                if line.iter().all(u8::is_ascii_whitespace) {
                    continue;
                }
                return Ok(Read::Line(line));
            }
            self.searched = self.buffer.len();
            if self.buffer.len() > limit {
                return Ok(Read::TooLong);
            }
            let n = self.inner.read(&mut chunk).await?;
            if n == 0 {
                return Ok(Read::Closed);
            }
            self.buffer.extend_from_slice(&chunk[..n]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn lines_are_read_whole_and_too_long_ones_end_the_reading() {
        let data: &[u8] = b"{\"a\":1}\n\n{\"b\"";
        let mut lines = Lines::new(data);
        assert_eq!(lines.next(100).await.unwrap(), Read::Line(b"{\"a\":1}".to_vec()));
        assert_eq!(lines.next(100).await.unwrap(), Read::Closed);
        let long: &[u8] = b"0123456789\n";
        assert_eq!(Lines::new(long).next(5).await.unwrap(), Read::TooLong);
    }

    #[tokio::test]
    async fn a_line_that_comes_in_many_reads_is_read_whole_and_the_next_after_it() {
        let mut data = vec![b'a'; 40 * 1024];
        data.extend_from_slice(b"\nb\n");
        let mut lines = Lines::new(data.as_slice());
        assert_eq!(lines.next(64 * 1024).await.unwrap(), Read::Line(vec![b'a'; 40 * 1024]));
        assert_eq!(lines.next(64 * 1024).await.unwrap(), Read::Line(b"b".to_vec()));
        assert_eq!(lines.next(64 * 1024).await.unwrap(), Read::Closed);
    }
}
