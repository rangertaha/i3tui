//! The link between an i3tui app, the **host**, and another program it
//! shows as one of its own components, the **child**: JSON lines, a
//! message a line, over a unix socket or TCP. See docs/extend/link.md.
//!
//! - [`Message`]: what goes over it, each with its `type`.
//! - [`Link`]: one end of a link, joined ([`Link::join`]) or taken from a
//!   [`Listener`]; split into a [`Reader`] and a [`Writer`] for a thread
//!   each.
//! - [`agree`]: which protocol version two ends speak, or why not.
//! - [`Rejoin`]: the waits between tries to join again.
//!
//! ```
//! use i3tui_link::{Hello, Message, PROTOCOL, Role};
//!
//! let hello = Message::Hello(Hello {
//!     role: Role::Child,
//!     name: "orders".to_owned(),
//!     instance: "6f1c".to_owned(),
//!     session: String::new(),
//!     protocol: PROTOCOL,
//!     can: vec!["set".to_owned()],
//! });
//! assert_eq!(Message::read(&hello.line()), Some(hello));
//! // A type this side doesn't know is left.
//! assert_eq!(Message::read(r#"{"type": "frame", "rows": []}"#), None);
//! ```

mod address;
mod link;
mod message;

pub use address::Address;
/// The JSON values messages carry.
pub use serde_json::Value;

pub use link::{Link, Listener, Reader, Rejoin, Writer};
pub use message::{Config, Event, Hello, Key, Look, Message, Role};

/// The protocol's version this build speaks.
pub const PROTOCOL: u32 = 1;

/// The environment variable a child finds its host's address in, as
/// `--link` gives it: `unix:/run/user/1000/i3tui/desk.sock`,
/// `tcp://host:port`.
pub const ENV: &str = "I3TUI_LINK";

/// The most bytes a line may hold: one longer is read past and left.
pub const LONGEST_LINE: usize = 1024 * 1024;

/// How often an end with nothing else to say sends `ping`.
pub const PING: std::time::Duration = std::time::Duration::from_secs(5);

/// How long an end hears nothing before it takes the link as down.
pub const QUIET: std::time::Duration = std::time::Duration::from_secs(15);

/// The version a host speaks with a child, given the host's and the
/// child's: the child's, when it's the host's or older.
///
/// # Errors
///
/// The child is newer than the host: the words for the `bye` that tells
/// it so, and for its pane.
pub fn agree(host: u32, child: u32) -> Result<u32, String> {
    if child <= host {
        Ok(child)
    } else {
        Err(format!(
            "it speaks the link's version {child}, and this app only up to {host}: update the app"
        ))
    }
}

/// The host's address as a child is given it: `--link ADDRESS` in `args`,
/// else [`ENV`]; none when neither says.
///
/// # Errors
///
/// What's given isn't an address.
pub fn address_from(args: impl IntoIterator<Item = String>) -> Result<Option<Address>, String> {
    let mut args = args.into_iter();
    let mut given = None;
    while let Some(arg) = args.next() {
        if arg == "--link" {
            given = args.next();
        } else if let Some(rest) = arg.strip_prefix("--link=") {
            given = Some(rest.to_owned());
        }
    }
    let given = given.or_else(|| std::env::var(ENV).ok().filter(|s| !s.is_empty()));
    given.map(|text| Address::parse(&text)).transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_child_as_new_as_the_host_or_older_is_taken() {
        assert_eq!(agree(2, 2), Ok(2));
        assert_eq!(agree(2, 1), Ok(1));
        let Err(why) = agree(1, 2) else {
            panic!("a newer child is refused")
        };
        assert!(
            why.contains("version 2") && why.contains("up to 1"),
            "{why}"
        );
    }

    #[test]
    fn link_in_the_arguments_is_the_address() {
        let args = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let Ok(Some(at)) = address_from(args(&["orders", "--link", "unix:/tmp/desk.sock"])) else {
            panic!("read")
        };
        assert_eq!(at.to_string(), "unix:/tmp/desk.sock");
        let Ok(Some(at)) = address_from(args(&["--link=tcp://127.0.0.1:7100"])) else {
            panic!("read")
        };
        assert_eq!(at.to_string(), "tcp://127.0.0.1:7100");
        assert!(address_from(args(&["--link", "nowhere"])).is_err());
    }
}
