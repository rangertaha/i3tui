//! A host and a child over a real link: they greet, messages go both
//! ways, what one side doesn't know is left, and a link that goes is read
//! as gone.

use std::io::Write;
use std::time::Duration;

use i3tui_link::{Address, Event, Hello, Link, Listener, Message, PROTOCOL, Rejoin, Role};
use serde_json::json;

fn hello(role: Role, name: &str) -> Hello {
    Hello {
        role,
        name: name.to_owned(),
        instance: "run-1".to_owned(),
        session: String::new(),
        protocol: PROTOCOL,
        can: vec!["event".to_owned(), "set".to_owned()],
    }
}

fn socket(test: &str) -> Address {
    Address::Unix(
        std::env::temp_dir().join(format!("i3tui-link-{test}-{}.sock", std::process::id())),
    )
}

/// The host listening at `at` in a thread: it greets the first child and
/// hands back the link and the child's hello.
fn host(at: &Address) -> std::thread::JoinHandle<(Link, Hello)> {
    let Ok(listener) = Listener::bind(at) else {
        panic!("listens at {at}")
    };
    std::thread::spawn(move || {
        let Ok(mut link) = listener.accept() else {
            panic!("takes the child")
        };
        let Ok(theirs) = link.greet(&hello(Role::Host, "desk")) else {
            panic!("greets")
        };
        (link, theirs)
    })
}

fn joined(at: &Address) -> (Link, Hello) {
    let start = std::time::Instant::now();
    loop {
        match Link::join(at, &hello(Role::Child, "orders")) {
            Ok(joined) => return joined,
            Err(_) if start.elapsed() < Duration::from_secs(5) => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(why) => panic!("joins: {why}"),
        }
    }
}

fn round_trip(at: &Address) {
    let host = host(at);
    let (mut child, hosts_hello) = joined(at);
    let Ok((mut host, childs_hello)) = host.join() else {
        panic!("host thread")
    };
    assert_eq!(
        (hosts_hello.role, hosts_hello.name.as_str()),
        (Role::Host, "desk")
    );
    assert_eq!(
        (childs_hello.role, childs_hello.instance.as_str()),
        (Role::Child, "run-1")
    );

    let event = Message::Event {
        event: Event {
            id: "tickets/Button#send".to_owned(),
            event: "press".to_owned(),
            value: json!("Send"),
        },
    };
    assert!(child.writer.send(&event).is_ok());
    assert_eq!(host.reader.recv().ok().flatten(), Some(event));

    let set = Message::Set {
        id: "tickets/Input#qty".to_owned(),
        value: Some(json!(500)),
        focus: None,
        hidden: None,
    };
    assert!(host.writer.send(&set).is_ok());
    assert_eq!(child.reader.recv().ok().flatten(), Some(set));

    child.writer.close();
    assert_eq!(host.reader.recv().ok().flatten(), None, "gone");
}

#[test]
fn a_host_and_a_child_greet_and_talk_over_a_unix_socket() {
    round_trip(&socket("unix"));
}

#[test]
fn and_over_tcp() {
    let Ok(listener) = Listener::bind(&Address::Tcp("127.0.0.1:0".to_owned())) else {
        panic!("listens")
    };
    let Ok(at) = listener.address() else {
        panic!("its port")
    };
    drop(listener);
    round_trip(&at);
}

#[test]
fn lines_this_side_doesnt_know_are_left() {
    let at = socket("unknown");
    let Ok(listener) = Listener::bind(&at) else {
        panic!("listens")
    };
    let Address::Unix(path) = &at else { panic!() };
    let Ok(mut raw) = std::os::unix::net::UnixStream::connect(path) else {
        panic!("connects")
    };
    let Ok(mut link) = listener.accept() else {
        panic!("takes it")
    };
    let _ = raw.write_all(
        b"not json\n{\"type\": \"frame\", \"rows\": []}\n{\"no\": \"type\"}\n{\"type\": \"title\", \"text\": \"Orders\"}\n",
    );
    assert_eq!(
        link.reader.recv().ok().flatten(),
        Some(Message::Title {
            text: "Orders".to_owned()
        })
    );
}

#[test]
fn a_unix_socket_a_live_host_listens_on_is_refused_and_one_left_is_taken_over() {
    let at = socket("taken");
    let Address::Unix(path) = &at else {
        panic!("a unix socket")
    };
    let Ok(live) = Listener::bind(&at) else {
        panic!("listens")
    };
    assert!(Listener::bind(&at).is_err(), "a live host's");
    drop(live);
    assert!(!path.exists(), "its socket goes with it");
    // A host that died leaves its socket, with no one listening.
    drop(std::os::unix::net::UnixListener::bind(path));
    assert!(path.exists());
    assert!(Listener::bind(&at).is_ok(), "taken over");
}

#[test]
fn the_waits_double_up_to_thirty_seconds_and_start_again_once_a_link_stayed_up() {
    let mut rejoin = Rejoin::default();
    let waits: Vec<u128> = (0..9)
        .map(|_| rejoin.wait(Duration::ZERO).as_millis())
        .collect();
    assert_eq!(
        waits,
        [250, 500, 1000, 2000, 4000, 8000, 16000, 30000, 30000]
    );
    assert_eq!(rejoin.wait(Duration::from_secs(10)).as_millis(), 250);
}
