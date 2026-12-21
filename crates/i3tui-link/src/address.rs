//! Where a link goes: a unix socket or TCP, written as sources write
//! theirs.

use std::fmt;
use std::path::PathBuf;

/// A host's address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    /// A unix socket, `unix:/run/user/1000/i3tui/desk.sock`.
    Unix(PathBuf),
    /// TCP, `tcp://host:port`.
    Tcp(String),
}

impl Address {
    /// The address `text` says.
    ///
    /// # Errors
    ///
    /// It's neither `unix:PATH` nor `tcp://HOST:PORT`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        if let Some(path) = text.strip_prefix("unix:") {
            if path.is_empty() {
                return Err("unix: needs a path, like unix:/tmp/desk.sock".to_owned());
            }
            return Ok(Self::Unix(PathBuf::from(path)));
        }
        if let Some(rest) = text.strip_prefix("tcp://") {
            return match rest.rsplit_once(':') {
                Some((host, port)) if !host.is_empty() && port.parse::<u16>().is_ok() => {
                    Ok(Self::Tcp(rest.to_owned()))
                }
                _ => Err("tcp:// needs a host and a port, like tcp://127.0.0.1:7100".to_owned()),
            };
        }
        Err(format!("{text}: a link is unix:PATH or tcp://HOST:PORT"))
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unix(path) => write!(f, "unix:{}", path.display()),
            Self::Tcp(at) => write!(f, "tcp://{at}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_reads_back_as_written() {
        for text in [
            "unix:/tmp/desk.sock",
            "tcp://127.0.0.1:7100",
            "tcp://desk:80",
        ] {
            assert_eq!(
                Address::parse(text).map(|a| a.to_string()),
                Ok(text.to_owned())
            );
        }
        for wrong in [
            "unix:",
            "tcp://desk",
            "tcp://:80",
            "exec:orders",
            "desk.sock",
        ] {
            assert!(Address::parse(wrong).is_err(), "{wrong}");
        }
    }
}
