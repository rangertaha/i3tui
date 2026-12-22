//! A message on i3's socket: `i3-ipc`, the payload's length and its
//! type, each a u32 in the machine's own byte order, then the payload,
//! JSON.

use std::io::{self, Read, Write};

/// What every message starts with.
pub const MAGIC: &[u8; 6] = b"i3-ipc";

/// The most bytes one payload may hold. A longer one is taken as a
/// broken connection, so a bad length can't fill the memory.
pub const LARGEST_MESSAGE: u32 = 64 << 20;

/// The bit set in an event's type.
pub const EVENT_BIT: u32 = 1 << 31;

/// The magic and the two numbers.
const HEADER: usize = 14;

/// A request, by its type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Message {
    /// Runs commands, as i3-msg does.
    RunCommand,
    /// The workspaces.
    GetWorkspaces,
    /// Subscribes to events.
    Subscribe,
    /// The outputs.
    GetOutputs,
    /// The layout tree.
    GetTree,
    /// The marks set on windows.
    GetMarks,
    /// A bar's config.
    GetBarConfig,
    /// i3's version.
    GetVersion,
    /// The binding modes.
    GetBindingModes,
    /// The config as it was last loaded.
    GetConfig,
    /// Sends a tick to the subscribers.
    SendTick,
    /// Syncs with an X11 client.
    Sync,
    /// The binding mode on now.
    GetBindingState,
    /// Any other, sway's `GET_INPUTS` (100) for one.
    Other(u32),
}

impl Message {
    /// Its type on the wire.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::RunCommand => 0,
            Self::GetWorkspaces => 1,
            Self::Subscribe => 2,
            Self::GetOutputs => 3,
            Self::GetTree => 4,
            Self::GetMarks => 5,
            Self::GetBarConfig => 6,
            Self::GetVersion => 7,
            Self::GetBindingModes => 8,
            Self::GetConfig => 9,
            Self::SendTick => 10,
            Self::Sync => 11,
            Self::GetBindingState => 12,
            Self::Other(code) => code,
        }
    }
}

/// An event, by its type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventKind {
    /// A workspace was focused, made, emptied, renamed or moved.
    Workspace,
    /// An output was added or taken away.
    Output,
    /// The binding mode changed.
    Mode,
    /// A window was made, focused, moved, closed or changed.
    Window,
    /// A bar's config changed.
    BarconfigUpdate,
    /// A binding ran.
    Binding,
    /// i3 is restarting or exiting.
    Shutdown,
    /// A tick someone sent.
    Tick,
    /// sway's: an input device was added, taken away or changed.
    Input,
    /// Any other, by its type with the event bit taken off.
    Other(u32),
}

impl EventKind {
    /// The ones a subscription to everything asks for.
    pub const ALL: [Self; 9] = [
        Self::Workspace,
        Self::Output,
        Self::Mode,
        Self::Window,
        Self::BarconfigUpdate,
        Self::Binding,
        Self::Shutdown,
        Self::Tick,
        Self::Input,
    ];

    /// The kind of an event whose type is `code`, the event bit set or
    /// not.
    #[must_use]
    pub const fn from_code(code: u32) -> Self {
        match code & !EVENT_BIT {
            0 => Self::Workspace,
            1 => Self::Output,
            2 => Self::Mode,
            3 => Self::Window,
            4 => Self::BarconfigUpdate,
            5 => Self::Binding,
            6 => Self::Shutdown,
            7 => Self::Tick,
            0x15 => Self::Input,
            other => Self::Other(other),
        }
    }

    /// Its name, as a subscription asks for it and as its topic is
    /// called: `workspace`, `window`, … An unknown one is `event`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Workspace => "workspace",
            Self::Output => "output",
            Self::Mode => "mode",
            Self::Window => "window",
            Self::BarconfigUpdate => "barconfig_update",
            Self::Binding => "binding",
            Self::Shutdown => "shutdown",
            Self::Tick => "tick",
            Self::Input => "input",
            Self::Other(_) => "event",
        }
    }

    /// The kind called `name`, as [`EventKind::name`] gives it.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// Writes one message, of type `code`, in one write.
///
/// # Errors
///
/// The write failed, or `payload` is past [`LARGEST_MESSAGE`].
pub fn write_message(to: &mut impl Write, code: u32, payload: &[u8]) -> io::Result<()> {
    let len = u32::try_from(payload.len())
        .ok()
        .filter(|len| *len <= LARGEST_MESSAGE)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "the message is too long"))?;
    let mut bytes = Vec::with_capacity(HEADER + payload.len());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&len.to_ne_bytes());
    bytes.extend_from_slice(&code.to_ne_bytes());
    bytes.extend_from_slice(payload);
    to.write_all(&bytes)?;
    to.flush()
}

/// Reads one message: its type and its payload. However the bytes come,
/// a few at a time or several messages at once, it reads exactly one.
/// `None` when the other end closed between messages.
///
/// # Errors
///
/// The read failed, the connection closed in the middle of a message,
/// or what came isn't a message: no magic, or a length past
/// [`LARGEST_MESSAGE`].
pub fn read_message(from: &mut impl Read) -> io::Result<Option<(u32, Vec<u8>)>> {
    let mut header = [0u8; HEADER];
    let mut got = 0;
    while got < HEADER {
        match from.read(&mut header[got..]) {
            Ok(0) if got == 0 => return Ok(None),
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "the connection closed in a message",
                ));
            }
            Ok(n) => got += n,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
            Err(err) => return Err(err),
        }
    }
    if &header[..6] != MAGIC {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "a message didn't start with i3-ipc",
        ));
    }
    let number = |at: usize| {
        u32::from_ne_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]])
    };
    let (len, code) = (number(6), number(10));
    if len > LARGEST_MESSAGE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("a message of {len} bytes, past the {LARGEST_MESSAGE} taken"),
        ));
    }
    let mut payload = vec![0u8; len as usize];
    from.read_exact(&mut payload)?;
    Ok(Some((code, payload)))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use super::{EVENT_BIT, EventKind, Message, read_message, write_message};

    #[test]
    fn a_message_goes_out_as_i3_reads_it() {
        let mut out = Vec::new();
        write_message(&mut out, Message::GetTree.code(), b"").unwrap();
        let mut want = b"i3-ipc".to_vec();
        want.extend_from_slice(&0u32.to_ne_bytes());
        want.extend_from_slice(&4u32.to_ne_bytes());
        assert_eq!(out, want);
        let back = read_message(&mut out.as_slice()).unwrap();
        assert_eq!(back, Some((4, Vec::new())));
    }

    #[test]
    fn event_kinds_read_by_code_and_name() {
        assert_eq!(EventKind::from_code(EVENT_BIT | 3), EventKind::Window);
        assert_eq!(EventKind::from_code(EVENT_BIT | 0x15), EventKind::Input);
        assert_eq!(
            EventKind::from_code(EVENT_BIT | 0x63),
            EventKind::Other(0x63)
        );
        for kind in EventKind::ALL {
            assert_eq!(EventKind::from_name(kind.name()), Some(kind));
        }
        assert_eq!(EventKind::from_name("event"), None);
    }
}
