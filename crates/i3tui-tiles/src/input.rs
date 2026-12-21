//! The terminal's key events, read as chords.
//!
//! A terminal sends characters, not keys: an upper-case letter arrives as
//! itself, with or without Shift reported, and Shift+Tab as a key of its
//! own. [`chord`] reads the event as it came and hands it on in its
//! normal form ([`Chord::normal`]), the form every binding is kept in.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::keys::{Chord, Key};

/// The chord of a key event in its normal form, `$mod` not yet told
/// from Alt. None for a key release, and for a key that is only a
/// modifier.
///
/// A terminal that tells keys apart (kitty's keyboard protocol) reports
/// the shifted character itself, Shift taken off, when it reports
/// alternate keys (the client asks it to); a layout's own shifted
/// character is then kept as it is. One that does not reports the key
/// under a symbol with Shift held (`3`, Shift), taken as the character
/// a US keyboard makes (`#`), the last guess. A Ctrl chord that shares
/// its control byte with another key is read as that key, with the kitty
/// protocol or without ([`crate::keys::LEGACY_CONTROLS`]).
#[must_use]
pub fn chord(event: &KeyEvent) -> Option<Chord> {
    if event.kind == KeyEventKind::Release {
        return None;
    }
    let mods = event.modifiers;
    let mut shift = mods.contains(KeyModifiers::SHIFT);
    let key = match event.code {
        KeyCode::Char(' ') => Key::Space,
        KeyCode::Char(c) => Key::Char(c),
        KeyCode::Enter => Key::Enter,
        KeyCode::Esc => Key::Esc,
        KeyCode::Tab => Key::Tab,
        KeyCode::BackTab => {
            shift = true;
            Key::Tab
        }
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Delete => Key::Delete,
        KeyCode::Insert => Key::Insert,
        KeyCode::Left => Key::Left,
        KeyCode::Right => Key::Right,
        KeyCode::Up => Key::Up,
        KeyCode::Down => Key::Down,
        KeyCode::Home => Key::Home,
        KeyCode::End => Key::End,
        KeyCode::PageUp => Key::PageUp,
        KeyCode::PageDown => Key::PageDown,
        KeyCode::F(n) => Key::F(n),
        _ => return None,
    };
    let chord = Chord {
        modifier: false,
        ctrl: mods.contains(KeyModifiers::CONTROL),
        alt: mods.contains(KeyModifiers::ALT),
        shift,
        key,
    };
    Some(chord.normal())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(code: KeyCode, mods: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, mods)
    }

    #[test]
    fn a_digit_or_symbol_with_shift_held_is_the_character_it_makes() {
        let read = |code, mods| chord(&event(code, mods)).unwrap_or_else(|| panic!("a chord"));
        let mods = KeyModifiers::ALT | KeyModifiers::SHIFT;
        let three = read(KeyCode::Char('3'), mods);
        assert_eq!(
            (three.key, three.shift, three.alt),
            (Key::Char('#'), false, true)
        );
        assert_eq!(read(KeyCode::Char(','), mods).key, Key::Char('<'));
        // As every other terminal sends them: the same chords.
        assert_eq!(three, read(KeyCode::Char('#'), KeyModifiers::ALT));
        // Space keeps its Shift: $mod+Shift+space is not $mod+space.
        let space = read(KeyCode::Char(' '), mods);
        assert_eq!((space.key, space.shift), (Key::Space, true));
    }

    #[test]
    fn a_layout_s_shifted_character_reported_is_taken_as_it_is() {
        // A UK keyboard's Alt+Shift+2, the terminal reporting its shifted
        // key (crossterm takes Shift off): `"`, never the US `@`.
        let quote = chord(&event(KeyCode::Char('"'), KeyModifiers::ALT));
        assert_eq!(
            quote.map(|chord| (chord.key, chord.shift)),
            Some((Key::Char('"'), false))
        );
        // German Shift+7 is `/`: kept, not turned into the US `?`.
        let slash = chord(&event(KeyCode::Char('/'), KeyModifiers::ALT));
        assert_eq!(slash.map(|chord| chord.key), Some(Key::Char('/')));
    }

    #[test]
    fn ctrl_i_left_bracket_and_m_are_tab_esc_and_enter() {
        for (c, key) in [('i', Key::Tab), ('[', Key::Esc), ('m', Key::Enter)] {
            let read = chord(&event(KeyCode::Char(c), KeyModifiers::CONTROL));
            assert_eq!(read, Some(Chord::plain(key)), "Ctrl+{c}");
        }
        // With Shift, a chord of its own. Alt only puts an ESC first.
        let shift = chord(&event(
            KeyCode::Char('i'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        ));
        assert_eq!(shift.map(|chord| chord.key), Some(Key::Char('i')));
        let alt = chord(&event(
            KeyCode::Char('i'),
            KeyModifiers::CONTROL | KeyModifiers::ALT,
        ));
        assert_eq!(
            alt.map(|chord| (chord.key, chord.alt)),
            Some((Key::Tab, true))
        );
    }

    const NONE: KeyModifiers = KeyModifiers::NONE;
    const CTRL: KeyModifiers = KeyModifiers::CONTROL;
    const CTRL_SHIFT: KeyModifiers = KeyModifiers::CONTROL.union(KeyModifiers::SHIFT);

    /// What crossterm reports for `byte` from a terminal without the kitty
    /// keyboard protocol, as its `parse_event` reads it.
    fn legacy(byte: u8) -> (KeyCode, KeyModifiers) {
        match byte {
            0x00 => (KeyCode::Char(' '), CTRL),
            0x09 => (KeyCode::Tab, NONE),
            0x0D => (KeyCode::Enter, NONE),
            0x1B => (KeyCode::Esc, NONE),
            0x7F => (KeyCode::Backspace, NONE),
            0x01..=0x1A => (KeyCode::Char(char::from(byte - 1 + b'a')), CTRL),
            0x1C..=0x1F => (KeyCode::Char(char::from(byte - 0x1C + b'4')), CTRL),
            _ => panic!("{byte:#04x} is no control byte"),
        }
    }

    /// Every key that sends `byte`, as crossterm reports it from a terminal
    /// with the kitty protocol: the key under any Shift, with its
    /// modifiers. `Ctrl+@` is `Ctrl+Shift+2` there, `Ctrl+_` is
    /// `Ctrl+Shift+minus`.
    fn kitty(byte: u8) -> Vec<(KeyCode, KeyModifiers)> {
        let ctrl = |c| (KeyCode::Char(c), CTRL);
        let ctrl_shift = |c| (KeyCode::Char(c), CTRL_SHIFT);
        match byte {
            0x00 => vec![ctrl(' '), ctrl('@'), ctrl_shift('2')],
            0x09 => vec![(KeyCode::Tab, NONE), ctrl('i')],
            0x0D => vec![(KeyCode::Enter, NONE), ctrl('m')],
            0x1B => vec![(KeyCode::Esc, NONE), ctrl('['), ctrl('3')],
            0x1C => vec![ctrl('\\'), ctrl('4')],
            0x1D => vec![ctrl(']'), ctrl('5')],
            0x1E => vec![ctrl('^'), ctrl_shift('6'), ctrl('6')],
            0x1F => vec![ctrl('_'), ctrl_shift('-'), ctrl('/'), ctrl('7')],
            0x7F => vec![(KeyCode::Backspace, NONE)],
            0x01..=0x1A => vec![ctrl(char::from(byte - 1 + b'a'))],
            _ => panic!("{byte:#04x} is no control byte"),
        }
    }

    #[test]
    fn every_control_byte_is_one_chord_with_the_kitty_protocol_or_without() {
        for byte in (0x00..=0x1F).chain([0x7F]) {
            for alt in [false, true] {
                // ESC ESC reads as a plain Esc without the protocol: the one
                // pair that can't be told apart.
                if alt && byte == 0x1B {
                    continue;
                }
                let with_alt = |(code, mods): (KeyCode, KeyModifiers)| {
                    let mods = if alt { mods | KeyModifiers::ALT } else { mods };
                    chord(&event(code, mods))
                };
                let read = with_alt(legacy(byte));
                assert!(read.is_some(), "{byte:#04x}");
                for kitty in kitty(byte) {
                    assert_eq!(with_alt(kitty), read, "{byte:#04x} as {kitty:?}, Alt {alt}");
                }
                // The binding's spelling reads as the key pressed.
                if let Some(read) = read {
                    let written = read.to_string().parse::<Chord>().map(Chord::normal);
                    assert_eq!(written, Ok(read), "{byte:#04x} written {read}");
                }
            }
        }
        // Backspace and Ctrl+h are two bytes, kept apart.
        let backspace = chord(&event(KeyCode::Backspace, NONE));
        assert_ne!(backspace, chord(&event(KeyCode::Char('h'), CTRL)));
    }

    #[test]
    fn every_legacy_control_s_byte_is_what_crossterm_reads() {
        for control in crate::keys::LEGACY_CONTROLS {
            let read = chord(&event(legacy(control.byte).0, legacy(control.byte).1));
            let spelled = Chord {
                ctrl: control.ctrl,
                ..Chord::plain(control.key)
            };
            assert_eq!(read, Some(spelled), "{:#04x}", control.byte);
            for alias in control.aliases {
                let alias = chord(&event(KeyCode::Char(*alias), CTRL));
                assert_eq!(alias, Some(spelled), "{:#04x}", control.byte);
            }
        }
    }

    #[test]
    fn an_upper_case_letter_is_the_letter_with_shift() {
        let alt_h = chord(&event(KeyCode::Char('H'), KeyModifiers::ALT));
        assert_eq!(
            alt_h,
            Some(Chord {
                alt: true,
                shift: true,
                ..Chord::plain(Key::Char('h'))
            })
        );
        // A capital Shift cannot give back is a character of its own.
        let dotted = chord(&event(KeyCode::Char('İ'), KeyModifiers::SHIFT));
        assert_eq!(dotted, Some(Chord::plain(Key::Char('İ'))));
        let title = chord(&event(KeyCode::Char('ǅ'), KeyModifiers::NONE));
        assert_eq!(title, Some(Chord::plain(Key::Char('ǅ'))));
        let e = chord(&event(KeyCode::Char('É'), KeyModifiers::NONE));
        assert_eq!(e, Some(Chord::plain(Key::Char('é')).shifted()));
        let insert = chord(&event(KeyCode::Insert, KeyModifiers::NONE));
        assert_eq!(insert, Some(Chord::plain(Key::Insert)));
        let back_tab = chord(&event(KeyCode::BackTab, KeyModifiers::NONE));
        assert_eq!(back_tab, Some(Chord::plain(Key::Tab).shifted()));
    }

    #[test]
    fn a_symbol_carries_no_shift_until_mod_makes_it_a_digit() {
        let Some(bang) = chord(&event(KeyCode::Char('!'), KeyModifiers::SHIFT)) else {
            panic!("a character is a chord");
        };
        assert_eq!(bang, Chord::plain(Key::Char('!')));
        assert_eq!(bang.under_mod(), Chord::with_mod(Key::Char('1')).shifted());
    }

    #[test]
    fn a_release_and_a_bare_modifier_are_no_chord() {
        let mut release = event(KeyCode::Char('a'), KeyModifiers::NONE);
        release.kind = KeyEventKind::Release;
        assert_eq!(chord(&release), None);
    }
}
