//! A config with lines it does not use says so once, as a notice, and
//! `config issues` lists each line with its number and why.

use i3tui_tiles::testing::Driver as _;
use i3tui_tiles::{Config, Level, Manager};

use crate::support::{Registry, press, screen, type_in};

fn loaded(text: &str) -> Manager {
    let mut config = crate::support::i3_config();
    config.extend_skipping(text);
    Manager::new(config, Box::new(Registry))
}

#[test]
fn a_config_with_unused_lines_posts_one_notice() {
    let m = loaded("hints on\nnope\nexec nm-applet\nbindsym $mod+t kill\nbindsym $mod+t open\n");
    let notices: Vec<_> = m.notices().iter().collect();
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert_eq!(notices[0].level, Level::Warn);
    assert!(
        notices[0].text.starts_with("3 config lines not used"),
        "{}",
        notices[0].text
    );
    assert!(
        notices[0].text.contains("config issues"),
        "{}",
        notices[0].text
    );
}

#[test]
fn a_config_that_reads_whole_posts_none() {
    let m = loaded("hints on\n");
    assert!(m.notices().is_empty(), "{:?}", m.notices());
}

#[test]
fn a_config_of_bad_lines_alone_says_the_defaults_are_used() {
    let m = Manager::new(Config::load("nope\nnope again\n"), Box::new(Registry));
    let text = m.notices().back().map(|notice| notice.text.clone());
    assert!(
        text.as_deref()
            .is_some_and(|text| text.contains("no config line read") && text.contains("defaults")),
        "{text:?}"
    );
}

#[test]
fn a_config_put_in_place_says_its_issues_once() {
    let mut m = loaded("hints on\n");
    let mut config = crate::support::i3_config();
    config.extend_skipping("hints on\nnope\n");
    m.set_config(config.clone());
    assert_eq!(m.notices().len(), 1, "{:?}", m.notices());
    assert!(m.notices()[0].text.starts_with("1 config line not used"));
    m.set_config(config);
    assert_eq!(m.notices().len(), 1, "the same issues are said once");
}

#[test]
fn a_setting_changed_at_run_time_keeps_the_config_s_issues_unsaid_again() {
    let mut m = loaded("hints on\nnope\n");
    assert_eq!(m.notices().len(), 1);
    let _ = m.run("set hints off");
    let _ = m.run("bind $mod+u kill");
    assert_eq!(m.notices().len(), 1, "{:?}", m.notices());
    assert_eq!(m.config().issues().len(), 1, "{:?}", m.config().issues());
}

#[test]
fn config_issues_lists_each_line_with_its_number_and_why() {
    let mut m = loaded("hints on\nnope\nexec nm-applet\n");
    press(&mut m, "colon");
    type_in(&mut m, "config issues");
    press(&mut m, "Return");
    let shown = screen(&mut m, 120, 20);
    assert!(shown.contains("line 2"), "{shown}");
    assert!(shown.contains("nope"), "{shown}");
    assert!(shown.contains("line 3"), "{shown}");
    assert!(shown.contains("a config starts no program"), "{shown}");
}

#[test]
fn config_issues_with_none_says_so() {
    let mut m = loaded("hints on\n");
    let _ = m.run("config issues");
    assert_eq!(m.message(), Some("every config line is used"));
}

/// A `default_pane` no component has is said, and the usual pane opened.
#[test]
fn a_default_pane_there_is_none_of_opens_the_usual_one() {
    let mut m = loaded("default_pane nosuch\n");
    let before = m.all_panes().len();
    let opened = m.open(None);
    assert!(opened.is_some(), "{:?}", m.take_failure());
    assert_eq!(m.all_panes().len(), before + 1);
    assert_eq!(m.take_failure(), None);
    let said = m.message().unwrap_or_default().to_owned();
    assert!(said.contains("default_pane nosuch: no such pane"), "{said}");
    // Asked for by name, it fails as before.
    assert_eq!(m.open(Some("nosuch")), None);
    assert!(m.take_failure().is_some());
}
