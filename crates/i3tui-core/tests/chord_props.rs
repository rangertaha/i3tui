//! A key written back reads as the same key: by itself, in `bind KEY
//! COMMAND`, and in a config's `bindsym KEY COMMAND`.

use i3tui_core::command::Command;
use i3tui_core::config::Config;
use i3tui_core::keys::{Chord, Key};
use proptest::prelude::*;

fn key() -> impl Strategy<Value = Key> {
    prop_oneof![
        prop::sample::select(vec![
            'a', 'z', 'A', '1', '0', '!', '+', '-', '"', '\'', ';', '#', '$', '\\', '[', ']', '{',
            ',', '.', '/', '=', 'é', 'É', 'ß', 'İ', '字',
        ])
        .prop_map(Key::Char),
        prop::sample::select(vec![
            Key::Enter,
            Key::Esc,
            Key::Tab,
            Key::Space,
            Key::Backspace,
            Key::Delete,
            Key::Left,
            Key::PageUp,
            Key::F(1),
            Key::F(35),
        ]),
    ]
}

fn chord() -> impl Strategy<Value = Chord> {
    (any::<[bool; 4]>(), key()).prop_map(|([modifier, ctrl, alt, shift], key)| Chord {
        modifier,
        ctrl,
        alt,
        shift,
        key,
    })
}

proptest! {
    #[test]
    fn a_key_written_reads_back_as_itself(chord in chord()) {
        let normal = chord.normal();
        let text = normal.to_string();
        let again = text.parse::<Chord>().map(Chord::normal);
        prop_assert_eq!(again, Ok(normal), "{}", text);
    }

    #[test]
    fn a_pane_s_own_key_reads_back(chord in chord()) {
        let command = Command::PaneBind(chord.normal(), Box::new(Command::Kill));
        let text = command.to_string();
        prop_assert_eq!(text.parse::<Command>(), Ok(command), "{}", text);
    }

    #[test]
    fn a_key_bound_in_a_config_is_the_key_written(chord in chord()) {
        // A key no terminal sends is refused, and Alt is `$mod` here.
        if !chord.can_arrive() || chord.alt {
            return Ok(());
        }
        let normal = chord.normal();
        // A `#` alone starts a comment in a config file, which names the
        // key as i3 does.
        let written = normal.to_string();
        let written = match written.strip_suffix('#') {
            Some(mods) => format!("{mods}numbersign"),
            None => written,
        };
        let text = format!("mode \"m\" {{\n    bindsym {written} kill\n}}\n");
        let config = Config::parse(&text);
        prop_assert!(config.is_ok(), "{}: {:?}", text, config);
        let config = config.unwrap_or_else(|_| Config::empty());
        prop_assert_eq!(config.binding("m", &normal), Some(&Command::Kill), "{}", text);
    }
}
