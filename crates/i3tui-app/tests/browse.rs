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
