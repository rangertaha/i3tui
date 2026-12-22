//! An app shown by another as one of its own components: given its host's
//! address (`--link ADDRESS` or `I3TUI_LINK`), it joins the host, takes
//! the host's colours and look, and sends every event of its components
//! up the link. It joins again with the link's waits when the link goes,
//! and an event that comes while it's down is dropped, never held to go
//! late. See docs/extend/link.md.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use i3tui_components::{ComponentEvent, EventTap, Look, Remote};
use i3tui_kernel::{Cx, Element, Provider, Stream, StreamSender, component};
use i3tui_link::{Address, Event, Hello, Link, Message, PROTOCOL, Rejoin, Role};
use i3tui_theme::{Theme, ThemeProvider};

/// What the host said, for the component.
enum Heard {
    /// Its settings.
    Config(i3tui_link::Config),
    /// A component's value, focus or hiding, by id.
    Set {
        id: String,
        value: Option<i3tui_link::Value>,
        focus: Option<bool>,
        hidden: Option<bool>,
    },
}

/// What goes to the host.
enum Out {
    /// A component's event.
    Event(ComponentEvent),
    /// The app is going.
    Bye,
}

/// The app's root, linked to the host at `at`.
#[derive(Clone)]
pub(crate) struct Linked {
    pub(crate) at: Address,
    /// The child's name, as the host knows it.
    pub(crate) name: String,
    pub(crate) child: std::rc::Rc<Element>,
}

impl PartialEq for Linked {
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at
            && self.name == other.name
            && std::rc::Rc::ptr_eq(&self.child, &other.child)
    }
}

/// `root` linked to the host at `at`, as the child named `name`.
pub(crate) fn linked(root: Element, at: Address, name: String) -> Element {
    component(
        render,
        Linked {
            at,
            name,
            child: std::rc::Rc::new(root),
        },
    )
}

fn render(cx: &mut Cx, p: &Linked) -> Element {
    let (sender, heard) = cx.use_stream::<Heard>(Stream::default());
    let out = cx.use_ref(|| None::<mpsc::Sender<Out>>);
    let theme = cx.use_state(|| None::<Theme>);
    let look = cx.use_state(|| None::<Look>);
    let remote = cx.use_state(Remote::default);
    let base = i3tui_theme::use_theme(cx);
    let start_out = out.clone();
    cx.use_effect((p.at.clone(), p.name.clone()), move |(at, name)| {
        let (tx, rx) = mpsc::channel();
        *start_out.borrow_mut() = Some(tx.clone());
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let (at, name) = (at.clone(), name.clone());
        let _ = std::thread::Builder::new()
            .name("i3tui-link".to_owned())
            .spawn(move || keep_joined(&at, &name, &sender, &rx, &stopping));
        move || {
            stop.store(true, Ordering::SeqCst);
            let _ = tx.send(Out::Bye);
        }
    });
    for h in heard {
        match h {
            Heard::Config(config) => {
                let colours = config.theme.iter().map(|(k, v)| (k.as_str(), v.as_str()));
                theme.set(Some(base.clone().with_role_colours(colours)));
                look.set(Some(Look {
                    plain: config.look.plain,
                    still: config.look.still,
                }));
            }
            Heard::Set {
                id,
                value,
                focus,
                hidden,
            } => remote.set(remote.get().set(&id, value, focus, hidden)),
        }
    }
    let tap_out = out.clone();
    let tap = EventTap::new(move |event| {
        if let Some(tx) = tap_out.borrow().as_ref() {
            let _ = tx.send(Out::Event(event.clone()));
        }
    });
    let mut root: Element = Provider::new(tap)
        .child(Provider::new(remote.get()).child((*p.child).clone()))
        .into();
    if let Some(look) = look.get() {
        root = Provider::new(look).child(root).into();
    }
    if let Some(theme) = theme.get() {
        root = ThemeProvider::new(theme).child(root).into();
    }
    root
}

/// Joins the host at `at` and keeps joined, till told to stop.
fn keep_joined(
    at: &Address,
    name: &str,
    heard: &StreamSender<Heard>,
    out: &mpsc::Receiver<Out>,
    stop: &AtomicBool,
) {
    let hello = Hello {
        role: Role::Child,
        name: name.to_owned(),
        instance: instance(),
        session: String::new(),
        protocol: PROTOCOL,
        can: vec!["config".to_owned()],
    };
    let mut rejoin = Rejoin::default();
    while !stop.load(Ordering::SeqCst) {
        let joined_at = Instant::now();
        if let Ok((link, _host)) = Link::join(at, &hello)
            && talk(link, heard, out)
        {
            return;
        }
        let wait = rejoin.wait(joined_at.elapsed());
        // Waits, and drops what came while it was down.
        let until = Instant::now() + wait;
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            match out.recv_timeout(left) {
                Ok(Out::Bye) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Ok(Out::Event(_)) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

/// One link's life: what the host says goes to the component, the
/// component's events go to the host, a ping when there's nothing else.
/// Whether the app is going.
fn talk(link: Link, heard: &StreamSender<Heard>, out: &mpsc::Receiver<Out>) -> bool {
    let Link {
        mut reader,
        mut writer,
    } = link;
    let down = Arc::new(AtomicBool::new(false));
    let reading_down = Arc::clone(&down);
    let to_component = heard.clone();
    let reading = std::thread::Builder::new()
        .name("i3tui-link-read".to_owned())
        .spawn(move || {
            while let Ok(Some(message)) = reader.recv() {
                match message {
                    Message::Bye { .. } => break,
                    Message::Config(config) => {
                        if to_component.send(Heard::Config(config)).is_err() {
                            break;
                        }
                    }
                    Message::Set {
                        id,
                        value,
                        focus,
                        hidden,
                    } => {
                        let set = Heard::Set {
                            id,
                            value,
                            focus,
                            hidden,
                        };
                        if to_component.send(set).is_err() {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            reading_down.store(true, Ordering::SeqCst);
        });
    let mut said = Instant::now();
    let going = loop {
        if down.load(Ordering::SeqCst) {
            break false;
        }
        // Wakes often enough to see the link go.
        let sent = match out.recv_timeout(Duration::from_millis(250)) {
            Ok(Out::Event(event)) => writer.send(&Message::Event {
                event: Event {
                    id: event.id,
                    event: event.event.to_owned(),
                    value: event.value,
                },
            }),
            Ok(Out::Bye) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                let _ = writer.send(&Message::Bye {
                    why: "quit".to_owned(),
                });
                break true;
            }
            Err(mpsc::RecvTimeoutError::Timeout) if said.elapsed() >= i3tui_link::PING => {
                writer.send(&Message::Ping)
            }
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
        };
        if sent.is_err() {
            break false;
        }
        said = Instant::now();
    };
    writer.close();
    if let Ok(reading) = reading {
        let _ = reading.join();
    }
    going
}

/// This run's own name, the same through its restarts of the link.
fn instance() -> String {
    static ONE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ONE.get_or_init(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        format!("{}-{nanos:x}", std::process::id())
    })
    .clone()
}
