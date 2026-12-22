//! An app shown by another as one of its own: it joins its host over a
//! real link, takes the host's colours, and sends its components' events.

use std::time::{Duration, Instant};

use i3tui_app::App;
use i3tui_app::testing::Terminal;
use i3tui_components::Button;
use i3tui_link::{Address, Config, Hello, Link, Listener, Message, PROTOCOL, Role};

fn socket(test: &str) -> Address {
    Address::Unix(
        std::env::temp_dir().join(format!("i3tui-linked-{test}-{}.sock", std::process::id())),
    )
}

fn host_hello() -> Hello {
    Hello {
        role: Role::Host,
        name: "desk".to_owned(),
        instance: String::new(),
        session: "s1".to_owned(),
        protocol: PROTOCOL,
        can: vec!["event".to_owned()],
    }
}

/// The host's end once the app has joined, and the app's hello: the app
/// is drawn meanwhile, so its link starts.
fn joined(listener: &Listener, app: &mut Terminal) -> (Link, Hello) {
    let taken = std::thread::scope(|s| {
        let accepting = s.spawn(|| listener.accept());
        let start = Instant::now();
        while !accepting.is_finished() && start.elapsed() < Duration::from_secs(5) {
            app.send([]);
            std::thread::sleep(Duration::from_millis(5));
        }
        accepting.join()
    });
    let Ok(Ok(mut link)) = taken else {
        panic!("the app never joined")
    };
    let Ok(theirs) = link.greet(&host_hello()) else {
        panic!("greets")
    };
    (link, theirs)
}

#[test]
fn a_linked_app_says_who_it_is_and_sends_its_components_events() {
    let at = socket("events");
    let Ok(listener) = Listener::bind(&at) else {
        panic!("listens")
    };
    let builder = App::builder()
        .root(Button::new("Send").id("send"))
        .name("orders")
        .link(at);
    let Ok(mut app) = Terminal::app(builder, 20, 3) else {
        panic!("runs")
    };
    let (mut host, child) = joined(&listener, &mut app);
    assert_eq!(
        (child.role, child.name.as_str(), child.protocol),
        (Role::Child, "orders", PROTOCOL)
    );
    assert_ne!(child.instance, "", "a run of its own");
    app.click(2, 0);
    app.send([]);
    let mut got = None;
    while let Ok(Some(message)) = host.reader.recv() {
        if let Message::Event { event } = message {
            got = Some(event);
            break;
        }
    }
    let Some(event) = got else {
        panic!("no event came")
    };
    assert_eq!((event.id.as_str(), event.event.as_str()), ("send", "press"));
    assert_eq!(event.value, serde_json::json!("Send"));
}

#[test]
fn a_linked_app_draws_in_the_hosts_colours() {
    let at = socket("colours");
    let Ok(listener) = Listener::bind(&at) else {
        panic!("listens")
    };
    let builder = App::builder().root(Button::new("Send")).link(at);
    let Ok(mut app) = Terminal::app(builder, 20, 3) else {
        panic!("runs")
    };
    let (mut host, _) = joined(&listener, &mut app);
    // Every role the host's one colour, so whatever the button draws
    // with is it.
    let theme = i3tui_theme::Role::all()
        .map(|role| (role.name().to_owned(), "#123456".to_owned()))
        .collect();
    let config = Config {
        theme,
        ..Config::default()
    };
    assert!(host.writer.send(&Message::Config(config)).is_ok());
    let hosts = ratatui::style::Color::Rgb(0x12, 0x34, 0x56);
    let start = Instant::now();
    let drawn_in = |app: &Terminal| {
        app.buffer()
            .content()
            .iter()
            .any(|cell| cell.fg == hosts || cell.bg == hosts)
    };
    while !drawn_in(&app) && start.elapsed() < Duration::from_secs(5) {
        app.send([]);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(drawn_in(&app), "{}", app.screen());
}

/// The host goes and comes back: the app joins again on its own, as the
/// same run, so the host can put it back where it was.
#[test]
fn a_linked_app_joins_again_as_the_same_run_when_the_host_comes_back() {
    let at = socket("again");
    let Ok(listener) = Listener::bind(&at) else {
        panic!("listens")
    };
    let builder = App::builder().root(Button::new("Send")).link(at.clone());
    let Ok(mut app) = Terminal::app(builder, 20, 3) else {
        panic!("runs")
    };
    let (host, first) = joined(&listener, &mut app);
    host.writer.close();
    drop(host);
    drop(listener);
    let Ok(listener) = Listener::bind(&at) else {
        panic!("listens again")
    };
    let (_, again) = joined(&listener, &mut app);
    assert_eq!(again.instance, first.instance);
}

/// The host sets an input's text by its id.
#[test]
fn the_host_sets_a_components_value_by_its_id() {
    let at = socket("set");
    let Ok(listener) = Listener::bind(&at) else {
        panic!("listens")
    };
    let builder = App::builder()
        .root(i3tui_components::Input::new("100").id("qty"))
        .link(at);
    let Ok(mut app) = Terminal::app(builder, 30, 3) else {
        panic!("runs")
    };
    let (mut host, _) = joined(&listener, &mut app);
    let set = Message::Set {
        id: "qty".to_owned(),
        value: Some(serde_json::json!("2500")),
        focus: None,
        hidden: None,
    };
    assert!(host.writer.send(&set).is_ok());
    let start = Instant::now();
    while !app.screen().contains("2500") && start.elapsed() < Duration::from_secs(5) {
        app.send([]);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(app.screen().contains("2500"), "{}", app.screen());
}

/// The host is told the keys of the component with the focus, for its
/// help.
#[test]
fn a_linked_app_tells_the_host_the_focused_components_keys() {
    let at = socket("keys");
    let Ok(listener) = Listener::bind(&at) else {
        panic!("listens")
    };
    let builder = App::builder()
        .root(i3tui_components::ButtonGroup::new(["Buy", "Sell"]).autofocus(true))
        .link(at);
    let Ok(mut app) = Terminal::app(builder, 30, 3) else {
        panic!("runs")
    };
    let (mut host, _) = joined(&listener, &mut app);
    // The focus lands as it first shows; then its keys go.
    for _ in 0..5 {
        app.send([]);
    }
    let keys = loop {
        match host.reader.recv() {
            Ok(Some(Message::Keys { keys })) if !keys.is_empty() => break keys,
            Ok(Some(_)) => {}
            other => panic!("no keys came: {other:?}"),
        }
    };
    assert!(
        keys.iter()
            .any(|k| k.keys == "h, Left" && k.does.contains("before")),
        "{keys:?}"
    );
}
