//! One end of a link: a stream of lines both ways, over a unix socket or
//! TCP.

use std::io::{self, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::Duration;

use i3tui_text::line::{LineRead, read_line};

use crate::{Address, Hello, LONGEST_LINE, Message, QUIET};

/// The stream under a link.
enum Stream {
    Unix(UnixStream),
    Tcp(TcpStream),
}

impl Stream {
    fn connect(at: &Address) -> io::Result<Self> {
        match at {
            Address::Unix(path) => UnixStream::connect(path).map(Self::Unix),
            Address::Tcp(at) => TcpStream::connect(at).map(Self::Tcp),
        }
    }

    fn try_clone(&self) -> io::Result<Self> {
        match self {
            Self::Unix(s) => s.try_clone().map(Self::Unix),
            Self::Tcp(s) => s.try_clone().map(Self::Tcp),
        }
    }

    fn set_read_timeout(&self, wait: Option<Duration>) -> io::Result<()> {
        match self {
            Self::Unix(s) => s.set_read_timeout(wait),
            Self::Tcp(s) => s.set_read_timeout(wait),
        }
    }

    fn shutdown(&self) {
        let _ = match self {
            Self::Unix(s) => s.shutdown(std::net::Shutdown::Both),
            Self::Tcp(s) => s.shutdown(std::net::Shutdown::Both),
        };
    }
}

impl io::Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Unix(s) => s.read(buf),
            Self::Tcp(s) => s.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Self::Unix(s) => s.write(buf),
            Self::Tcp(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Unix(s) => s.flush(),
            Self::Tcp(s) => s.flush(),
        }
    }
}

/// The reading half of a link.
pub struct Reader {
    from: BufReader<Stream>,
    line: Vec<u8>,
}

impl Reader {
    /// The next message: none once the other end has gone. Lines that
    /// aren't a message this side knows, or are past
    /// [`LONGEST_LINE`], are left.
    ///
    /// # Errors
    ///
    /// The stream failed, or nothing came for [`QUIET`]: the link is down.
    pub fn recv(&mut self) -> io::Result<Option<Message>> {
        loop {
            match read_line(&mut self.from, &mut self.line, LONGEST_LINE)? {
                LineRead::End => return Ok(None),
                LineRead::TooLong => {}
                LineRead::Line => {
                    if let Some(message) = Message::read(&String::from_utf8_lossy(&self.line)) {
                        return Ok(Some(message));
                    }
                }
            }
        }
    }
}

/// The writing half of a link.
pub struct Writer {
    to: Stream,
}

impl Writer {
    /// Sends `message`, a line of its own.
    ///
    /// # Errors
    ///
    /// The stream failed: the link is down.
    pub fn send(&mut self, message: &Message) -> io::Result<()> {
        let mut line = message.line();
        line.push('\n');
        self.to.write_all(line.as_bytes())?;
        self.to.flush()
    }

    /// Ends the link both ways: the other end reads its end, and so does
    /// a thread reading this end.
    pub fn close(&self) {
        self.to.shutdown();
    }
}

/// One end of a link.
pub struct Link {
    /// Reads.
    pub reader: Reader,
    /// Writes.
    pub writer: Writer,
}

impl Link {
    fn of(stream: Stream) -> io::Result<Self> {
        stream.set_read_timeout(Some(QUIET))?;
        let to = stream.try_clone()?;
        Ok(Self {
            reader: Reader {
                from: BufReader::new(stream),
                line: Vec::new(),
            },
            writer: Writer { to },
        })
    }

    /// Joins the host at `at`, says `hello`, and reads the host's.
    ///
    /// # Errors
    ///
    /// It couldn't connect, the link went, or the first message wasn't a
    /// `hello`.
    pub fn join(at: &Address, hello: &Hello) -> io::Result<(Self, Hello)> {
        let mut link = Self::of(Stream::connect(at)?)?;
        let theirs = link.greet(hello)?;
        Ok((link, theirs))
    }

    /// Says `hello` and reads the other end's.
    ///
    /// # Errors
    ///
    /// The link went, or the other end's first message wasn't a `hello`.
    pub fn greet(&mut self, hello: &Hello) -> io::Result<Hello> {
        self.writer.send(&Message::Hello(hello.clone()))?;
        match self.reader.recv()? {
            Some(Message::Hello(theirs)) => Ok(theirs),
            Some(Message::Bye { why }) => Err(io::Error::other(format!("left: {why}"))),
            Some(_) => Err(io::Error::other("its first message wasn't hello")),
            None => Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
        }
    }
}

/// Where a host takes its children's links.
pub enum Listener {
    /// On a unix socket, removed when it goes.
    Unix(UnixListener, PathBuf),
    /// On TCP.
    Tcp(TcpListener),
}

impl Listener {
    /// Listens at `at`. A unix socket left by a host that's gone is taken
    /// over; one a live host listens on is refused.
    ///
    /// # Errors
    ///
    /// It couldn't listen there.
    pub fn bind(at: &Address) -> io::Result<Self> {
        match at {
            Address::Unix(path) => {
                if path.exists() {
                    if UnixStream::connect(path).is_ok() {
                        return Err(io::Error::new(
                            io::ErrorKind::AddrInUse,
                            format!("{} is another host's", path.display()),
                        ));
                    }
                    std::fs::remove_file(path)?;
                }
                if let Some(folder) = path.parent() {
                    std::fs::create_dir_all(folder)?;
                }
                Ok(Self::Unix(UnixListener::bind(path)?, path.clone()))
            }
            Address::Tcp(at) => TcpListener::bind(at).map(Self::Tcp),
        }
    }

    /// The address it listens at, as a child is given it.
    ///
    /// # Errors
    ///
    /// Its TCP address can't be told.
    pub fn address(&self) -> io::Result<Address> {
        match self {
            Self::Unix(_, path) => Ok(Address::Unix(path.clone())),
            Self::Tcp(listener) => Ok(Address::Tcp(listener.local_addr()?.to_string())),
        }
    }

    /// The next child's link, waiting for one.
    ///
    /// # Errors
    ///
    /// Taking it failed.
    pub fn accept(&self) -> io::Result<Link> {
        let stream = match self {
            Self::Unix(listener, _) => Stream::Unix(listener.accept()?.0),
            Self::Tcp(listener) => Stream::Tcp(listener.accept()?.0),
        };
        Link::of(stream)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        if let Self::Unix(_, path) = self {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// The waits between tries to join again, as a source's: a quarter
/// second, doubled each time it fails again, up to 30 seconds, from a
/// quarter second again once a link stayed up
/// [`i3tui_runtime::STEADY`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rejoin {
    tries: u32,
}

impl Rejoin {
    /// How long to wait before the next try, the last link having stayed
    /// up `stayed` (zero when it never joined).
    pub fn wait(&mut self, stayed: Duration) -> Duration {
        if stayed >= i3tui_runtime::STEADY {
            self.tries = 0;
        }
        let wait = i3tui_runtime::backoff(self.tries);
        self.tries = self.tries.saturating_add(1);
        wait
    }
}
