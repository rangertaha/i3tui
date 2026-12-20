//! Keys: a [`Chord`] is one key with its modifiers, as a binding names it
//! and as the terminal sends it.
//!
//! A binding is written as i3 writes it: `$mod+Shift+h`, `$mod+Return`,
//! `Escape`. `$mod` is the modifier every tree command hangs on
//! ([`ModKey`]): a key held (Alt), or a prefix chord pressed first
//! (`Ctrl+a`, as tmux has it), for the terminals and desktops that keep
//! Alt for themselves.
//!
//! A terminal sends characters, not keys, so one key arrives and is
//! written several ways (`Shift+1`, `!`, `exclam`). [`Chord::normal`] is
//! the one place they become one chord: every binder keeps that form and
//! every key pressed is looked up by it, so a lookup is an exact match.

use std::fmt;
use std::str::FromStr;

/// A key, without its modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    /// A character key, lower case for a letter.
    Char(char),
    /// Return.
    Enter,
    /// Escape.
    Esc,
    /// Tab.
    Tab,
    /// The space bar.
    Space,
    /// Backspace.
    Backspace,
    /// Delete.
    Delete,
    /// Insert.
    Insert,
    /// The left arrow.
    Left,
    /// The right arrow.
    Right,
    /// The up arrow.
    Up,
    /// The down arrow.
    Down,
    /// Home.
    Home,
    /// End.
    End,
    /// Page Up.
    PageUp,
    /// Page Down.
    PageDown,
    /// A function key.
    F(u8),
}

/// `c`'s one lower-case letter, where Shift on it types `c` again (`H`
/// → `h`, `h` → `h`); none for a letter whose lower case is more than
/// one (`İ`) or that Shift does not make (titlecase `ǅ`): a key read
/// from a terminal, a config and a call alike.
#[must_use]
pub fn lower_of(c: char) -> Option<char> {
    let mut lower = c.to_lowercase();
    let (Some(l), None) = (lower.next(), lower.next()) else {
        return None;
    };
    (l == c || upper_of(l) == Some(c)).then_some(l)
}

/// `c`'s one upper-case letter, as Shift types it: none where it is more
/// than one (`ß` → `SS`).
#[must_use]
pub fn upper_of(c: char) -> Option<char> {
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(u), None) => Some(u),
        _ => None,
    }
}

/// The names a config may give a key that is not written as itself: i3's
/// (X11's) and the plain ones.
const NAMES: &[(&str, Key)] = &[
    ("return", Key::Enter),
    ("enter", Key::Enter),
    // The keypad's Enter sends a terminal's Enter.
    ("kp_enter", Key::Enter),
    // The rest of the keypad sends the characters on its keys.
    ("kp_0", Key::Char('0')),
    ("kp_1", Key::Char('1')),
    ("kp_2", Key::Char('2')),
    ("kp_3", Key::Char('3')),
    ("kp_4", Key::Char('4')),
    ("kp_5", Key::Char('5')),
    ("kp_6", Key::Char('6')),
    ("kp_7", Key::Char('7')),
    ("kp_8", Key::Char('8')),
    ("kp_9", Key::Char('9')),
    ("kp_add", Key::Char('+')),
    ("kp_subtract", Key::Char('-')),
    ("kp_multiply", Key::Char('*')),
    ("kp_divide", Key::Char('/')),
    ("kp_decimal", Key::Char('.')),
    ("kp_equal", Key::Char('=')),
    ("escape", Key::Esc),
    ("esc", Key::Esc),
    ("tab", Key::Tab),
    ("space", Key::Space),
    ("backspace", Key::Backspace),
    ("delete", Key::Delete),
    ("insert", Key::Insert),
    ("left", Key::Left),
    ("right", Key::Right),
    ("up", Key::Up),
    ("down", Key::Down),
    ("home", Key::Home),
    ("end", Key::End),
    ("prior", Key::PageUp),
    ("pageup", Key::PageUp),
    ("page_up", Key::PageUp),
    ("next", Key::PageDown),
    ("pagedown", Key::PageDown),
    ("page_down", Key::PageDown),
    ("comma", Key::Char(',')),
    ("period", Key::Char('.')),
    ("colon", Key::Char(':')),
    ("semicolon", Key::Char(';')),
    ("question", Key::Char('?')),
    ("slash", Key::Char('/')),
    ("plus", Key::Char('+')),
    ("minus", Key::Char('-')),
    ("equal", Key::Char('=')),
    ("bracketleft", Key::Char('[')),
    ("bracketright", Key::Char(']')),
    ("backslash", Key::Char('\\')),
    ("bar", Key::Char('|')),
    ("grave", Key::Char('`')),
    // The rest of X11's names for what Shift makes, as i3 users write
    // them (`bindsym percent`).
    ("exclam", Key::Char('!')),
    ("at", Key::Char('@')),
    ("numbersign", Key::Char('#')),
    ("dollar", Key::Char('$')),
    ("percent", Key::Char('%')),
    ("asciicircum", Key::Char('^')),
    ("ampersand", Key::Char('&')),
    ("asterisk", Key::Char('*')),
    ("parenleft", Key::Char('(')),
    ("parenright", Key::Char(')')),
    ("underscore", Key::Char('_')),
    ("braceleft", Key::Char('{')),
    ("braceright", Key::Char('}')),
    ("quotedbl", Key::Char('"')),
    ("apostrophe", Key::Char('\'')),
    ("asciitilde", Key::Char('~')),
    ("less", Key::Char('<')),
    ("greater", Key::Char('>')),
];

/// The characters a US keyboard has over its other keys' symbols, with
/// those symbols.
const SHIFTED_SYMBOLS: &[(char, char)] = &[
    ('<', ','),
    ('>', '.'),
    ('?', '/'),
    (':', ';'),
    ('"', '\''),
    ('{', '['),
    ('}', ']'),
    ('|', '\\'),
    ('_', '-'),
    ('+', '='),
    ('~', '`'),
];

/// The character Shift makes of key `c` on a US keyboard (`3` → `#`, `,`
/// → `<`), as a terminal that sends characters sends it: none for a key
/// that is no digit or symbol.
#[must_use]
pub fn shifted_char(c: char) -> Option<char> {
    SHIFTED_DIGITS
        .iter()
        .chain(SHIFTED_SYMBOLS)
        .find(|(_, under)| *under == c)
        .map(|(over, _)| *over)
}

/// The characters a US keyboard has over the digits, with their digits.
const SHIFTED_DIGITS: &[(char, char)] = &[
    ('!', '1'),
    ('@', '2'),
    ('#', '3'),
    ('$', '4'),
    ('%', '5'),
    ('^', '6'),
    ('&', '7'),
    ('*', '8'),
    ('(', '9'),
    (')', '0'),
];

/// A control byte a terminal sends for a Ctrl chord, and the one chord
/// i3tui reads it as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegacyControl {
    /// The byte, as a terminal without the kitty keyboard protocol sends it.
    pub byte: u8,
    /// The key it's read as.
    pub key: Key,
    /// Whether Ctrl stays on it: `Ctrl+]`, but plain `Tab`.
    pub ctrl: bool,
    /// The keys that send the same byte with Ctrl, read as `key`.
    pub aliases: &'static [char],
}

/// The control bytes more than one key sends, each with the one spelling
/// a binding uses for it. Without the kitty keyboard protocol a terminal
/// sends one byte for all of them, and the terminal reader names the byte
/// its own way (0x1D as `Ctrl+5`). With the protocol the same keys come as
/// themselves (`Ctrl+]`, `Ctrl+i`). [`Chord::normal`] folds both to the
/// spelling here, so a binding fires in either terminal.
///
/// Two pairs share no byte and stay apart: Backspace sends DEL (0x7F) and
/// `Ctrl+h` sends 0x08, and a line of text erases on both
/// ([`Chord::erases`]). `Ctrl+j` is 0x0A, never Enter in raw mode.
pub const LEGACY_CONTROLS: &[LegacyControl] = &[
    LegacyControl {
        byte: 0x00,
        key: Key::Space,
        ctrl: true,
        aliases: &['@', '2'],
    },
    LegacyControl {
        byte: 0x09,
        key: Key::Tab,
        ctrl: false,
        aliases: &['i'],
    },
    LegacyControl {
        byte: 0x0D,
        key: Key::Enter,
        ctrl: false,
        aliases: &['m'],
    },
    LegacyControl {
        byte: 0x1B,
        key: Key::Esc,
        ctrl: false,
        aliases: &['['],
    },
    LegacyControl {
        byte: 0x1C,
        key: Key::Char('\\'),
        ctrl: true,
        aliases: &['4'],
    },
    LegacyControl {
        byte: 0x1D,
        key: Key::Char(']'),
        ctrl: true,
        aliases: &['5'],
    },
    LegacyControl {
        byte: 0x1E,
        key: Key::Char('^'),
        ctrl: true,
        aliases: &['6'],
    },
    LegacyControl {
        byte: 0x1F,
        key: Key::Char('_'),
        ctrl: true,
        aliases: &['7', '/'],
    },
];

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Char(c) => write!(f, "{c}"),
            Self::Enter => f.write_str("Return"),
            Self::Esc => f.write_str("Escape"),
            Self::Tab => f.write_str("Tab"),
            Self::Space => f.write_str("Space"),
            Self::Backspace => f.write_str("BackSpace"),
            Self::Delete => f.write_str("Delete"),
            Self::Insert => f.write_str("Insert"),
            Self::Left => f.write_str("Left"),
            Self::Right => f.write_str("Right"),
            Self::Up => f.write_str("Up"),
            Self::Down => f.write_str("Down"),
            Self::Home => f.write_str("Home"),
            Self::End => f.write_str("End"),
            Self::PageUp => f.write_str("PageUp"),
            Self::PageDown => f.write_str("PageDown"),
            Self::F(n) => write!(f, "F{n}"),
        }
    }
}

impl FromStr for Key {
    type Err = KeyError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let lower = text.to_lowercase();
        if let Some((_, key)) = NAMES.iter().find(|(name, _)| *name == lower) {
            return Ok(*key);
        }
        if let Some(n) = lower.strip_prefix('f').and_then(|n| n.parse::<u8>().ok())
            // X11's range, so every F key a terminal sends binds.
            && (1..=35).contains(&n)
        {
            return Ok(Self::F(n));
        }
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            // The case stays: a chord reads an upper-case letter as the
            // letter with Shift, and a leader key keeps it as written.
            (Some(c), None) if !c.is_whitespace() => Ok(Self::Char(c)),
            _ => Err(KeyError(text.to_owned())),
        }
    }
}

/// A key name no key has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyError(pub String);

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "no key is named {:?}", self.0)
    }
}

impl std::error::Error for KeyError {}

/// One key with its modifiers.
// Four modifiers, each held or not, independently: flags are what they are.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Chord {
    /// `$mod`: held with the key, or pressed before it as the prefix.
    pub modifier: bool,
    /// Ctrl.
    pub ctrl: bool,
    /// Alt, when it is not `$mod`.
    pub alt: bool,
    /// Shift.
    pub shift: bool,
    /// The key.
    pub key: Key,
}

impl Chord {
    /// `key` alone.
    #[must_use]
    pub const fn plain(key: Key) -> Self {
        Self {
            modifier: false,
            ctrl: false,
            alt: false,
            shift: false,
            key,
        }
    }

    /// `$mod` and `key`.
    #[must_use]
    pub const fn with_mod(key: Key) -> Self {
        Self {
            modifier: true,
            ..Self::plain(key)
        }
    }

    /// This chord with Shift.
    #[must_use]
    pub const fn shifted(mut self) -> Self {
        self.shift = true;
        self
    }

    /// Whether this chord erases the character before the cursor in a
    /// line of text: Backspace, as a terminal sends it either way (DEL,
    /// or ^H, which comes as Ctrl+h), as readline takes both.
    #[must_use]
    pub fn erases(&self) -> bool {
        !self.modifier
            && !self.alt
            && match self.key {
                Key::Backspace => true,
                Key::Char('h') => self.ctrl && !self.shift,
                _ => false,
            }
    }

    /// The character this chord types into a line of text, when it types
    /// one: a character key or the space bar, with Shift at most.
    #[must_use]
    pub fn typed(&self) -> Option<char> {
        if self.modifier || self.ctrl || self.alt {
            return None;
        }
        match self.key {
            Key::Space => Some(' '),
            Key::Char(c) if self.shift => c.to_uppercase().next(),
            Key::Char(c) => Some(c),
            _ => None,
        }
    }

    /// The one form of this chord, which every binding is kept in and
    /// every key pressed is looked up by, however it was written or
    /// reported. A terminal sends characters, not keys, so the same key
    /// comes several ways:
    ///
    /// - an upper-case letter is the letter with Shift (`H` is `Shift+h`),
    ///   where Shift gives it back; one it does not (`İ`) is a character
    ///   of its own, with no Shift
    /// - Shift with a digit or sign is the character it makes on a US
    ///   keyboard (`Shift+1` is `!`, `Alt+Shift+semicolon` is `Alt+:`),
    ///   and Shift on a sign with none over it is dropped, as a terminal
    ///   reports a layout's own shifted character with no Shift
    /// - with `$mod`, the character over a digit is the digit with Shift
    ///   (`$mod+!` is `$mod+Shift+1`): `$mod`'s digits are workspaces,
    ///   written as i3 writes them
    /// - a Ctrl chord that shares its control byte with another key is
    ///   that key ([`LEGACY_CONTROLS`]): `Ctrl+i` is `Tab`, `Ctrl+5` is
    ///   `Ctrl+]`
    ///
    /// A keypad name already reads as the key it types (`KP_Add` is `+`).
    #[must_use]
    pub fn normal(self) -> Self {
        // Before and after: `$mod+Ctrl+@` is NUL before `$mod` makes `@`
        // a digit, and `Ctrl+Shift+2` only after Shift makes it `@`.
        let chord = self.legacy_alias().unwrap_or(self).normal_char();
        if let Some(alias) = chord.legacy_alias() {
            return alias;
        }
        // `$mod` keeps Shift with a digit, `$mod+Ctrl+Shift+2`, but the
        // terminal sends the byte of what's over it: `@`, so NUL.
        if chord.shift
            && let Key::Char(c) = chord.key
            && let Some(over) = shifted_char(c)
            && let Some(alias) = (Self {
                shift: false,
                key: Key::Char(over),
                ..chord
            })
            .legacy_alias()
        {
            return alias;
        }
        chord
    }

    /// [`Self::normal`] but for the control bytes.
    fn normal_char(mut self) -> Self {
        let Key::Char(c) = self.key else { return self };
        if c.is_alphabetic() {
            match lower_of(c) {
                Some(lower) => {
                    self.shift |= lower != c;
                    self.key = Key::Char(lower);
                }
                None => self.shift = false,
            }
            return self;
        }
        if self.shift && !(self.modifier && c.is_ascii_digit()) {
            self.key = Key::Char(shifted_char(c).unwrap_or(c));
            self.shift = false;
        }
        if self.modifier
            && let Key::Char(c) = self.key
            && let Some((_, digit)) = SHIFTED_DIGITS.iter().find(|(over, _)| *over == c)
        {
            self.key = Key::Char(*digit);
            self.shift = true;
        }
        self
    }

    /// Whether a terminal can ever send this chord as written: Shift
    /// with a sign that has nothing over it (`Shift+question`) arrives
    /// as the sign alone, and `$mod` with the character over a digit is
    /// written `$mod+Shift+` the digit. A Ctrl chord that shares its
    /// control byte with another key arrives as that key
    /// ([`Self::legacy_alias`]). Bound as written, any of them would be
    /// some other key, so a binder refuses them before [`Self::normal`].
    #[must_use]
    pub fn can_arrive(&self) -> bool {
        let Key::Char(c) = self.key else { return true };
        let symbol_with_shift =
            self.shift && !c.is_alphabetic() && !c.is_ascii_digit() && shifted_char(c).is_none();
        let digit_symbol_under_mod =
            self.modifier && SHIFTED_DIGITS.iter().any(|(over, _)| *over == c);
        !(symbol_with_shift || digit_symbol_under_mod || self.legacy_alias().is_some())
    }

    /// The chord this one arrives as when it's a Ctrl chord whose control
    /// byte is another key's ([`LEGACY_CONTROLS`]): `Ctrl+i` is `Tab`,
    /// `Ctrl+5` and `Alt+Ctrl+5` are `Ctrl+]` and `Alt+Ctrl+]`. None for
    /// a chord that's its own spelling. Alt and `$mod` stay, as Alt only
    /// puts an ESC before the byte.
    #[must_use]
    pub fn legacy_alias(&self) -> Option<Self> {
        if !self.ctrl || self.shift {
            return None;
        }
        let Key::Char(c) = self.key else { return None };
        LEGACY_CONTROLS
            .iter()
            .find(|legacy| legacy.aliases.contains(&c))
            .map(|legacy| Self {
                ctrl: legacy.ctrl,
                key: legacy.key,
                ..*self
            })
    }

    /// This chord as typed with `$mod` let go: what under [`Self::under_mod`]
    /// it came from, a digit with Shift the character over it again
    /// (`$mod+Shift+1` was `!`). For a `$mod` key handed to a program.
    #[must_use]
    pub fn as_typed(mut self) -> Self {
        self.modifier = false;
        if self.shift
            && let Key::Char(c) = self.key
            && let Some((over, _)) = SHIFTED_DIGITS.iter().find(|(_, digit)| *digit == c)
        {
            self.key = Key::Char(*over);
            self.shift = false;
        }
        self
    }

    /// This chord as one `$mod` was held or prefixed for, in its normal
    /// form: a character over a digit is the digit with Shift.
    #[must_use]
    pub fn under_mod(self) -> Self {
        Self {
            modifier: true,
            ..self
        }
        .normal()
    }

    /// The key this chord is as a leader key names it: a plain key, or a
    /// letter with Shift as its upper case (`Shift+w` is `W`), read from
    /// the normal form. None with Ctrl, Alt or `$mod`, or with Shift on a
    /// key that is no character (Shift+Up is not Up).
    #[must_use]
    pub fn leader_key(self) -> Option<Key> {
        let chord = self.normal();
        if chord.ctrl || chord.alt || chord.modifier {
            return None;
        }
        match chord.key {
            Key::Char(c) if chord.shift => Some(Key::Char(c.to_uppercase().next().unwrap_or(c))),
            _ if chord.shift => None,
            key => Some(key),
        }
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in [
            (self.modifier, "$mod"),
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
        ] {
            if held {
                write!(f, "{name}+")?;
            }
        }
        self.key.fmt(f)
    }
}

impl FromStr for Chord {
    type Err = KeyError;

    /// Reads `$mod+Shift+h`: modifiers, then one key, joined by `+`.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (mods, key) = match text.rsplit_once('+') {
            // `$mod+plus` is the way to write the plus key; a trailing
            // `+` is the key itself.
            Some((mods, "")) => (mods.strip_suffix('+').unwrap_or(mods), "+"),
            Some((mods, key)) => (mods, key),
            None => ("", text),
        };
        let mut chord = Self::plain(key.parse()?);
        // An upper-case letter is the letter with Shift, as a terminal
        // sends it (`H` is `Shift+h`), so it never replaces the
        // lower-case binding; any letter, not only ASCII, where Shift
        // gives it back (İ is a character of its own, as the terminal's
        // key reads it).
        if let Key::Char(c) = chord.key
            && let Some(lower) = lower_of(c)
            && lower != c
        {
            chord.key = Key::Char(lower);
            chord.shift = true;
        }
        for name in mods.split('+').filter(|name| !name.is_empty()) {
            match name.to_lowercase().as_str() {
                "$mod" => chord.modifier = true,
                "ctrl" | "control" => chord.ctrl = true,
                "alt" | "mod1" => chord.alt = true,
                "shift" => chord.shift = true,
                _ => return Err(KeyError(name.to_owned())),
            }
        }
        Ok(chord)
    }
}

/// What `$mod` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModKey {
    /// Alt, held with the key: i3's `Mod1`.
    Alt,
    /// A chord pressed before the key, as tmux's prefix is.
    Prefix(Chord),
}

impl ModKey {
    /// Its name, as help shows it: `Alt`, `Ctrl+a`.
    #[must_use]
    pub fn name(self) -> String {
        match self {
            Self::Alt => "Alt".to_owned(),
            Self::Prefix(chord) => chord.to_string(),
        }
    }
}

impl FromStr for ModKey {
    type Err = KeyError;

    /// Reads what `set $mod` is given: `Mod1` or `Alt`, or a chord to
    /// use as the prefix (`Ctrl+a`).
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.to_lowercase().as_str() {
            "mod1" | "alt" => Ok(Self::Alt),
            _ => {
                // Normal, as the key pressed is: `Ctrl+i` is Tab, no prefix.
                let chord = text.parse::<Chord>()?.normal();
                if chord.modifier || !(chord.ctrl || chord.alt) {
                    return Err(KeyError(text.to_owned()));
                }
                Ok(Self::Prefix(chord))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backspace_erases_as_a_terminal_sends_it_either_way() {
        let erases = |text: &str| text.parse::<Chord>().is_ok_and(|chord| chord.erases());
        assert!(erases("BackSpace"));
        // ^H, as many terminals send Backspace.
        assert!(erases("Ctrl+h"));
        assert!(!erases("h"));
        assert!(!erases("$mod+Ctrl+h"));
        assert!(!erases("Ctrl+Shift+h"));
    }

    #[test]
    fn a_binding_reads_as_i3_writes_it_and_prints_back() {
        for (text, shown) in [
            ("$mod+Shift+h", "$mod+Shift+h"),
            ("$mod+Return", "$mod+Return"),
            ("$mod+comma", "$mod+,"),
            ("Escape", "Escape"),
            ("$mod+Shift+space", "$mod+Shift+Space"),
            ("question", "?"),
            ("Ctrl+a", "Ctrl+a"),
            ("$mod++", "$mod++"),
            ("F5", "F5"),
        ] {
            assert_eq!(
                text.parse::<Chord>().map(|chord| chord.to_string()),
                Ok(shown.to_owned())
            );
        }
    }

    #[test]
    fn a_capital_is_its_letter_with_shift_where_shift_gives_it_back() {
        let read = |text: &str| text.parse::<Chord>().ok();
        assert_eq!(read("H"), Some(Chord::plain(Key::Char('h')).shifted()));
        assert_eq!(read("É"), Some(Chord::plain(Key::Char('é')).shifted()));
        // As a terminal's key reads them: characters of their own.
        assert_eq!(read("İ"), Some(Chord::plain(Key::Char('İ'))));
        assert_eq!(read("\u{212a}"), Some(Chord::plain(Key::Char('\u{212a}'))));
        assert_eq!(upper_of('ß'), None);
    }

    #[test]
    fn a_name_no_key_or_modifier_has_is_refused() {
        assert_eq!(
            "$mod+nokey".parse::<Chord>(),
            Err(KeyError("nokey".to_owned()))
        );
        assert_eq!(
            "Hyper+h".parse::<Chord>(),
            Err(KeyError("Hyper".to_owned()))
        );
        assert!("".parse::<Chord>().is_err());
    }

    #[test]
    fn a_digit_typed_under_mod_with_shift_is_read_from_the_character_over_it() {
        let bang = Chord::plain(Key::Char('!'));
        assert_eq!(bang.under_mod(), Chord::with_mod(Key::Char('1')).shifted());
        assert_eq!(
            Chord::plain(Key::Char('h')).under_mod(),
            Chord::with_mod(Key::Char('h'))
        );
    }

    #[test]
    fn every_way_a_key_is_written_or_sent_has_one_normal_form() {
        let normal = |text: &str| text.parse::<Chord>().map(Chord::normal).ok();
        for (one, other) in [
            ("Shift+1", "!"),
            ("Shift+exclam", "!"),
            ("Alt+Shift+1", "Alt+!"),
            ("Ctrl+Shift+comma", "Ctrl+<"),
            ("$mod+!", "$mod+Shift+1"),
            ("$mod+Shift+semicolon", "$mod+:"),
            ("KP_Add", "plus"),
            ("Ctrl+m", "Return"),
            ("Ctrl+i", "Tab"),
            ("Ctrl+bracketleft", "Escape"),
            ("Ctrl+5", "Ctrl+bracketright"),
            ("Ctrl+4", "Ctrl+backslash"),
            ("Ctrl+6", "Ctrl+asciicircum"),
            ("Ctrl+Shift+6", "Ctrl+asciicircum"),
            ("Ctrl+7", "Ctrl+underscore"),
            ("Ctrl+slash", "Ctrl+underscore"),
            ("Ctrl+Shift+minus", "Ctrl+underscore"),
            ("Ctrl+at", "Ctrl+space"),
            ("Ctrl+Shift+2", "Ctrl+space"),
            ("Ctrl+2", "Ctrl+space"),
            ("$mod+Ctrl+Shift+2", "$mod+Ctrl+space"),
            ("$mod+Ctrl+at", "$mod+Ctrl+space"),
            ("$mod+Ctrl+5", "$mod+Ctrl+bracketright"),
            ("Alt+Ctrl+i", "Alt+Tab"),
            ("Shift+W", "W"),
            ("Shift+question", "?"),
        ] {
            assert_eq!(normal(one), normal(other), "{one} and {other}");
        }
        // Shift stays where it makes another key.
        assert_ne!(normal("$mod+Shift+1"), normal("$mod+1"));
        assert_ne!(normal("Shift+Tab"), normal("Tab"));
        assert_ne!(normal("Ctrl+Shift+m"), normal("Return"));
        assert_ne!(normal("Ctrl+h"), normal("BackSpace"));
        assert_ne!(normal("Ctrl+3"), normal("Escape"));
    }

    #[test]
    fn a_chord_types_its_character_unless_a_modifier_is_held() {
        assert_eq!(Chord::plain(Key::Char('h')).typed(), Some('h'));
        assert_eq!(Chord::plain(Key::Char('h')).shifted().typed(), Some('H'));
        assert_eq!(Chord::plain(Key::Space).typed(), Some(' '));
        assert_eq!(Chord::with_mod(Key::Char('h')).typed(), None);
        assert_eq!(Chord::plain(Key::Enter).typed(), None);
    }

    #[test]
    fn mod_is_alt_or_a_prefix_chord_with_a_modifier_of_its_own() {
        assert_eq!("Mod1".parse(), Ok(ModKey::Alt));
        assert_eq!(
            "Ctrl+a".parse(),
            Ok(ModKey::Prefix(Chord {
                ctrl: true,
                ..Chord::plain(Key::Char('a'))
            }))
        );
        assert!(
            "a".parse::<ModKey>().is_err(),
            "a plain key would take every key typed"
        );
    }
}
