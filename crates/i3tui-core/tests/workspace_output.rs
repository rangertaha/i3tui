//! i3's `workspace N output NAME` puts a workspace on a monitor. A
//! terminal has one screen, so the line reads and names nothing.
use i3tui_core::config::Config;

#[test]
fn an_output_line_reads_and_names_no_workspace() {
    let Ok(config) = Config::parse("workspace 1 output HDMI-1\nworkspace 2 mail\n") else {
        panic!("the lines read");
    };
    assert_eq!(config.workspaces.get(&1), None);
    assert_eq!(config.workspaces.get(&2).map(String::as_str), Some("mail"));
}

#[test]
fn a_quoted_number_reads_as_the_number() {
    let Ok(config) =
        Config::parse("set $ws1 \"1\"\nworkspace $ws1 output HDMI-1\nworkspace \"2\" mail\n")
    else {
        panic!("the lines read");
    };
    assert_eq!(config.workspaces.get(&1), None);
    assert_eq!(config.workspaces.get(&2).map(String::as_str), Some("mail"));
}
