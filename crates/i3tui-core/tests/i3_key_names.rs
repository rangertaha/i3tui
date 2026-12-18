//! The names i3 (X11) gives keys read as the keys a terminal sends.

use i3tui_core::keys::{Chord, Key};

#[test]
fn keypad_enter_and_the_page_keys_read_by_i3_s_names() {
    let read = |name: &str| name.parse::<Chord>().ok();
    assert_eq!(read("KP_Enter"), Some(Chord::plain(Key::Enter)));
    assert_eq!(read("Page_Up"), Some(Chord::plain(Key::PageUp)));
    assert_eq!(read("Page_Down"), Some(Chord::plain(Key::PageDown)));
    assert_eq!(read("$mod+Page_Up"), "$mod+PageUp".parse().ok());
}

#[test]
fn every_f_key_x11_names_reads_and_reads_back() {
    for n in 1..=35 {
        let key = format!("F{n}").parse::<Key>().ok();
        assert_eq!(key, Some(Key::F(n)), "F{n}");
        assert_eq!(Key::F(n).to_string().parse::<Key>().ok(), key);
    }
    assert!("F36".parse::<Key>().is_err());
    assert!("F0".parse::<Key>().is_err());
}

#[test]
fn the_keypad_reads_as_the_characters_it_sends() {
    let read = |name: &str| name.parse::<Key>().ok();
    assert_eq!(read("KP_0"), Some(Key::Char('0')));
    assert_eq!(read("KP_9"), Some(Key::Char('9')));
    assert_eq!(read("KP_Add"), Some(Key::Char('+')));
    assert_eq!(read("KP_Subtract"), Some(Key::Char('-')));
    assert_eq!(read("KP_Multiply"), Some(Key::Char('*')));
    assert_eq!(read("KP_Divide"), Some(Key::Char('/')));
    assert_eq!(read("KP_Decimal"), Some(Key::Char('.')));
    assert_eq!(read("KP_Equal"), Some(Key::Char('=')));
    assert_eq!("$mod+KP_1".parse::<Chord>().ok(), "$mod+1".parse().ok());
}

#[test]
fn a_keypad_line_leaves_the_plain_key_its_binding() {
    use i3tui_core::config::{Config, DEFAULT_MODE};
    let bound = |text: &str| {
        let config = Config::load(text);
        let chord: Chord = "$mod+minus".parse().unwrap_or_else(|_| unreachable!());
        config
            .binding(DEFAULT_MODE, &chord)
            .map(ToString::to_string)
    };
    let volume = "bindsym $mod+KP_Subtract exec pactl set-sink-volume @DEFAULT_SINK@ -5%";
    let plain = "bindsym $mod+minus split v";
    assert_eq!(
        bound(&format!("{plain}\n{volume}\n")).as_deref(),
        Some("split v")
    );
    assert_eq!(
        bound(&format!("{volume}\n{plain}\n")).as_deref(),
        Some("split v")
    );
}

#[test]
fn a_later_keypad_line_binds_its_key_again() {
    use i3tui_core::config::{Config, DEFAULT_MODE};
    let bound = |text: &str| {
        let config = Config::load(text);
        let chord: Chord = "$mod+minus".parse().unwrap_or_else(|_| unreachable!());
        config
            .binding(DEFAULT_MODE, &chord)
            .map(ToString::to_string)
    };
    let first = "bindsym $mod+KP_Subtract exec pactl a";
    assert_eq!(
        bound(&format!("{first}\nbindsym $mod+KP_Subtract exec pactl b\n")).as_deref(),
        Some("host exec pactl b")
    );
    assert_eq!(
        bound(&format!("{first}\nbindsym $mod+KP_Subtract nop\n")),
        None
    );
}
