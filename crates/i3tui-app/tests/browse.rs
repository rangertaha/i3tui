//! Which URLs the runner opens in the system's browser.

use i3tui_app::browsable;

#[test]
fn web_and_mail_links_open() {
    for url in [
        "https://example.com",
        "http://example.com/a?b=c#d",
        "HTTPS://Example.com/",
        "Http://localhost:8080",
        "mailto:someone@example.com",
        "MAILTO:someone@example.com?subject=hi",
    ] {
        assert_eq!(browsable(url), Ok(()), "{url}");
    }
}

#[test]
fn local_files_and_other_schemes_are_refused() {
    for url in [
        "file:///etc/passwd",
        "FILE:///tmp/x",
        "/etc/passwd",
        "./run.sh",
        "~/notes.txt",
        "C:\\Windows\\notepad.exe",
        "https.evil:payload",
        "https.evil://example.com",
        "httpsx://example.com",
        "javascript:alert(1)",
        "smb://host/share",
        "https:",
        "https://",
        "https:example.com",
        "mailto:",
        " https://example.com",
        "https://exa mple.com",
        "https://example.com\n--flag",
        "",
    ] {
        let Err(why) = browsable(url) else {
            panic!("{url:?} should be refused");
        };
        assert!(!why.is_empty(), "{url:?} says why");
    }
}

#[test]
fn the_opener_is_called_in_one_place_after_the_check() {
    // A second call to it would open a URL no one checked.
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut calls = Vec::new();
    for entry in std::fs::read_dir(&src).into_iter().flatten().flatten() {
        let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
        for (at, line) in text.lines().enumerate() {
            if line.contains("open::that") {
                calls.push(format!("{}:{}", entry.path().display(), at + 1));
            }
        }
    }
    assert_eq!(calls.len(), 1, "{calls:?}");
    let run = std::fs::read_to_string(src.join("run.rs")).unwrap_or_default();
    let body = run
        .split("fn browse(url: &str)")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .unwrap_or_default();
    let checked = body.find("browsable(url)?");
    let opened = body.find("open::that");
    assert!(
        checked.is_some() && opened.is_some() && checked < opened,
        "{body}"
    );
}

/// A plain app with a link, focused, after Enter on it.
fn followed(url: &str) -> i3tui_app::testing::Terminal {
    use i3tui_app::App;
    use i3tui_app::testing::Terminal;
    use i3tui_components::Link;
    use ratatui::crossterm::event::{KeyCode, KeyModifiers};

    let link = Link::to("Docs", url).autofocus(true);
    let builder = App::builder().root(link);
    let mut t = match Terminal::app(builder, 40, 4) {
        Ok(t) => t,
        Err(why) => panic!("the app builds: {why}"),
    };
    t.until(|screen| screen.contains("Docs"));
    t.key(KeyCode::Enter, KeyModifiers::NONE);
    t
}

/// A link followed in a plain app reaches the browser, as a copy reaches
/// the clipboard.
#[test]
fn a_link_followed_opens_in_the_browser() {
    let t = followed("https://example.com/docs");
    assert_eq!(t.browsed(), ["https://example.com/docs"], "{}", t.screen());
}

/// A link to what the runner won't open, a local file, opens nothing.
#[test]
fn a_link_the_runner_refuses_opens_nothing() {
    let t = followed("file:///etc/passwd");
    assert!(t.browsed().is_empty(), "{:?}", t.browsed());
}
