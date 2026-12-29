//! Socket.Available's kernel unread-byte count. The wire reader uses exact
//! frame reads directly on TcpStream and does not prefetch a later frame.
use std::{io, net::TcpStream};

pub use dof100_socket_available::available;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    pub character: Option<u16>,
    pub queued_bytes: i32,
    pub before_reply: bool,
    pub reminder: i64,
}
impl Clock {
    pub fn for_character(&mut self, character: u16) {
        if self.character != Some(character) {
            *self = Self {
                character: Some(character),
                ..Self::default()
            };
        }
    }
    pub fn begin_frame(&mut self, opcode: u16, length: usize) -> io::Result<()> {
        let length =
            i32::try_from(length).map_err(|_| io::Error::other("frame length exceeds Int32"))?;
        self.before_reply = opcode == 1956 && self.queued_bytes > 0;
        if self.queued_bytes > 0 {
            self.queued_bytes = (self.queued_bytes - length).max(0);
        }
        Ok(())
    }
    pub fn mark_reply(&mut self, stream: &TcpStream) -> io::Result<()> {
        self.queued_bytes = available(stream)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        time::{Duration, Instant},
    };
    #[test]
    fn actual_kernel_available_follows_exact_consumption_without_prefetch() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        client.write_all(&[1, 2, 3, 4, 5, 6]).unwrap();
        let start = Instant::now();
        while available(&server).unwrap() != 6 {
            assert!(start.elapsed() < Duration::from_secs(2));
            std::thread::yield_now();
        }
        let mut clock = Clock::default();
        clock.for_character(1);
        clock.mark_reply(&server).unwrap();
        assert_eq!(clock.queued_bytes, 6);
        server.read_exact(&mut [0; 2]).unwrap();
        assert_eq!(available(&server).unwrap(), 4);
        clock.begin_frame(637, 2).unwrap();
        assert!(!clock.before_reply);
        assert_eq!(clock.queued_bytes, 4);
        server.read_exact(&mut [0; 4]).unwrap();
        assert_eq!(available(&server).unwrap(), 0);
        clock.begin_frame(1956, 4).unwrap();
        assert!(clock.before_reply);
        assert_eq!(clock.queued_bytes, 0);
        clock.begin_frame(1956, 33).unwrap();
        assert!(!clock.before_reply);
        clock.queued_bytes = 17;
        clock.for_character(2);
        assert_eq!(clock.queued_bytes, 0);
    }
}
