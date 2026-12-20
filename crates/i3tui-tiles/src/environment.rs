//! What's around i3tui on Linux, looked at once at start: the window
//! manager's Alt keys (i3 or sway, asked over its IPC socket) and tmux's
//! Esc delay and extended keys. Each finding is one line of `:config
//! issues`, with the line that fixes it.
//!
//! Nothing here blocks or fails. It runs on a thread of its own, and a
//! missing socket, a tmux that doesn't answer or a reply that doesn't
//! read is said nowhere.

use std::path::Path;
use std::time::Duration;

use crate::config::{Config, INPUT_MODE};
use crate::keys::{Chord, ModKey};

/// How long the window manager and tmux each get to answer.
const WITHIN: Duration = Duration::from_secs(2);

/// The most of a reply that's read: an i3 config is a few kilobytes.
const MOST: usize = 4 << 20;

/// i3 IPC's `GET_CONFIG`, the config i3 last loaded, as sway has it too.
/// See <https://i3wm.org/docs/ipc.html#_get_config>.
const GET_CONFIG: u32 = 9;

/// What was found around i3tui.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Environment {
    /// i3 or sway, when one answered.
    pub wm: Option<Wm>,
    /// tmux, when i3tui runs inside it.
    pub tmux: Option<Tmux>,
}

/// i3 or sway, as its config binds Alt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wm {
    /// `i3` or `sway`.
    pub name: String,
    /// The keys its default mode binds on Mod1 (Alt), as i3tui writes
    /// them with `$mod` as Alt: `$mod+Return`.
    pub alt_keys: Vec<Chord>,
}

/// tmux's options that change how keys arrive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tmux {
    /// `escape-time`, in milliseconds.
    pub escape_ms: Option<u64>,
    /// `tmux -V`'s major and minor version: 3.5a is (3, 5).
    pub version: Option<(u32, u32)>,
    /// `extended-keys`: off, on or always.
    pub extended_keys: Option<String>,
    /// `extended-keys-format` (3.5 on): xterm or csi-u.
    pub extended_format: Option<String>,
}

impl Environment {
    /// Looks at the window manager (`$SWAYSOCK`, `$I3SOCK`) and tmux
    /// (`$TMUX`). Slow when they are: run it off the UI thread.
    #[must_use]
    pub fn detect() -> Self {
        let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
        let wm = [("sway", "SWAYSOCK"), ("i3", "I3SOCK")]
            .into_iter()
            .find_map(|(name, socket)| Some((name, var(socket)?)))
            .and_then(|(name, socket)| {
                let text = ask_wm(Path::new(&socket))?;
                Some(Wm {
                    name: name.to_owned(),
                    alt_keys: wm_alt_keys(&text),
                })
            });
        let tmux = var("TMUX").map(|_| Tmux::ask());
        Self { wm, tmux }
    }

    /// Its findings as `:config issues` lines, each with its fix: none
    /// when nothing clashes.
    #[must_use]
    pub fn issues(&self, config: &Config) -> Vec<String> {
        let mut issues = Vec::new();
        if let Some(wm) = &self.wm
            && let Some(issue) = wm.issue(config)
        {
            issues.push(issue);
        }
        if let Some(tmux) = &self.tmux {
            issues.extend(tmux.issues());
        }
        issues
    }
}

impl Wm {
    /// The keys it takes that i3tui binds, said once with the two fixes.
    /// None while i3tui's `$mod` is a prefix, which takes no Alt key.
    fn issue(&self, config: &Config) -> Option<String> {
        if config.modkey != ModKey::Alt {
            return None;
        }
        let mut lost: Vec<Chord> = Vec::new();
        for chord in &self.alt_keys {
            let bound = config
                .mode_binding(INPUT_MODE, chord)
                .is_some_and(|command| *command != crate::command::Command::Nop);
            if bound && !lost.contains(chord) {
                lost.push(*chord);
            }
        }
        if lost.is_empty() {
            return None;
        }
        let keys: Vec<String> = lost.iter().map(|chord| shown(*chord)).collect();
        Some(format!(
            "{} takes {} Alt key{} i3tui binds, so they never get here: {}. \
             Fix: put {} on Super with `set $mod Mod4` in its config, or put i3tui on \
             the Ctrl+] prefix with `set $mod Ctrl+bracketright` in i3tui's",
            self.name,
            lost.len(),
            if lost.len() == 1 { "" } else { "s" },
            keys.join(", "),
            self.name
        ))
    }
}

/// A `$mod` chord as `Alt+` writes it.
fn shown(chord: Chord) -> String {
    Chord {
        modifier: false,
        alt: true,
        ..chord.as_typed()
    }
    .to_string()
}

impl Tmux {
    /// Asks the tmux i3tui runs in for its options, through the one
    /// place a program starts. A question it doesn't answer is none.
    fn ask() -> Self {
        let show = |option: &str| tmux(&["show", "-gv", option]);
        let version = tmux(&["-V"]).and_then(|said| tmux_version(&said));
        Self {
            escape_ms: show("escape-time").and_then(|ms| ms.trim().parse().ok()),
            version,
            extended_keys: show("extended-keys").map(|said| said.trim().to_owned()),
            extended_format: version
                .filter(|version| *version >= (3, 5))
                .and_then(|_| show("extended-keys-format"))
                .map(|said| said.trim().to_owned()),
        }
    }

    /// Esc's delay over 50 ms, and extended keys off where the version
    /// has them.
    fn issues(&self) -> Vec<String> {
        let mut issues = Vec::new();
        if let Some(ms) = self.escape_ms.filter(|ms| *ms > 50) {
            issues.push(format!(
                "tmux waits {ms} ms after Esc before it passes it on, so Esc lags here. \
                 Fix it in tmux.conf: `set -sg escape-time 10`"
            ));
        }
        let off = self.extended_keys.as_deref().is_none_or(|on| on == "off");
        let fix = match self.version {
            Some(version) if version >= (3, 5) => {
                let csi_u = self.extended_format.as_deref() == Some("csi-u");
                (off || !csi_u)
                    .then_some("`set -s extended-keys on` and `set -s extended-keys-format csi-u`")
            }
            Some(version) if version >= (3, 2) => off.then_some("`set -s extended-keys on`"),
            _ => None,
        };
        if let Some(fix) = fix {
            issues.push(format!(
                "tmux sends Ctrl+Shift keys as plain Ctrl and Alt+Esc as Esc. \
                 Fix it in tmux.conf: {fix}"
            ));
        }
        issues
    }
}

/// What `tmux` says to `args`, none when it fails.
fn tmux(args: &[&str]) -> Option<String> {
    let program = i3tui_runtime::Program::new("tmux").args(args.iter().copied());
    let (out, exit) = i3tui_runtime::output(&program, 4096, WITHIN).ok()?;
    exit.ok()
        .then(|| String::from_utf8_lossy(&out).into_owned())
}

/// `tmux -V`'s version: `tmux 3.5a` is (3, 5), `tmux next-3.6` is (3, 6).
/// None for `tmux master`, which has no number.
#[must_use]
pub fn tmux_version(said: &str) -> Option<(u32, u32)> {
    let word = said.split_whitespace().nth(1)?;
    let number = word.trim_start_matches(|c: char| !c.is_ascii_digit());
    let (major, rest) = number.split_once('.')?;
    let minor: String = rest.chars().take_while(char::is_ascii_digit).collect();
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// The config the window manager at `socket` last loaded, asked with
/// i3 IPC's `GET_CONFIG`. None when it isn't there, doesn't answer in
/// time, or answers something else.
#[cfg(unix)]
#[must_use]
pub fn ask_wm(socket: &Path) -> Option<String> {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixStream;

    let mut stream = UnixStream::connect(socket).ok()?;
    stream.set_read_timeout(Some(WITHIN)).ok()?;
    stream.set_write_timeout(Some(WITHIN)).ok()?;
    // A message is "i3-ipc", its payload's length and its type, both u32
    // in the machine's byte order, then the payload: none here.
    let mut asked = b"i3-ipc".to_vec();
    asked.extend_from_slice(&0u32.to_ne_bytes());
    asked.extend_from_slice(&GET_CONFIG.to_ne_bytes());
    stream.write_all(&asked).ok()?;
    let mut head = [0u8; 14];
    stream.read_exact(&mut head).ok()?;
    let (magic, sizes) = head.split_at(6);
    let (length, kind) = sizes.split_at(4);
    let length = usize::try_from(u32::from_ne_bytes(length.try_into().ok()?)).ok()?;
    let kind = u32::from_ne_bytes(kind.try_into().ok()?);
    if magic != b"i3-ipc" || kind != GET_CONFIG || length > MOST {
        return None;
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).ok()?;
    let reply: serde_json::Value = serde_json::from_slice(&body).ok()?;
    reply.get("config")?.as_str().map(str::to_owned)
}

/// There's no i3 off Unix.
#[cfg(not(unix))]
#[must_use]
pub fn ask_wm(_socket: &Path) -> Option<String> {
    None
}

/// The keys an i3 or sway config binds on Mod1 (Alt) in its default
/// mode, as i3tui's `$mod` chords: `set $mod Mod1` with `bindsym
/// $mod+Return exec …` is `$mod+Return`. A key with Super (Mod4) too
/// never comes from a terminal, and a mode's keys only bind in it, so
/// both are left out. A key i3tui has no name for is left out too.
#[must_use]
pub fn wm_alt_keys(text: &str) -> Vec<Chord> {
    let mut vars: Vec<(String, String)> = Vec::new();
    let mut depth = 0usize;
    let mut found = Vec::new();
    let joined = text.replace("\\\n", " ");
    for line in joined.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        if line.ends_with('{') {
            depth += 1;
            continue;
        }
        if line.starts_with('}') {
            depth = depth.saturating_sub(1);
            continue;
        }
        match words.as_slice() {
            ["set", name, value, ..] if name.starts_with('$') => {
                vars.push(((*name).to_owned(), (*value).to_owned()));
                // The longest name first, so `$mod` never eats `$mods`. Bytes
                // are enough here: it only orders names that share a start.
                #[allow(clippy::disallowed_methods)]
                vars.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
            }
            ["bindsym", rest @ ..] if depth == 0 => {
                let Some(key) = rest.iter().find(|word| !word.starts_with("--")) else {
                    continue;
                };
                let mut key = (*key).to_owned();
                for (name, value) in &vars {
                    key = key.replace(name.as_str(), value);
                }
                if let Some(chord) = alt_chord(&key)
                    && !found.contains(&chord)
                {
                    found.push(chord);
                }
            }
            _ => {}
        }
    }
    found
}

/// An i3 key (`Mod1+Shift+q`) as i3tui's `$mod` chord, when it's on Mod1
/// and on no other mod key.
fn alt_chord(key: &str) -> Option<Chord> {
    let mut parts: Vec<&str> = key.split('+').collect();
    let name = parts.pop()?;
    let mut alt = false;
    let mut written = vec!["$mod".to_owned()];
    for part in parts {
        match part.to_lowercase().as_str() {
            "mod1" | "alt" => alt = true,
            "shift" => written.push("Shift".to_owned()),
            "control" | "ctrl" => written.push("Ctrl".to_owned()),
            // NumLock's, held or not.
            "mod2" => {}
            _ => return None,
        }
    }
    if !alt {
        return None;
    }
    written.push(name.to_owned());
    let chord: Chord = written.join("+").parse().ok()?;
    Some(chord.normal())
}

#[cfg(test)]
mod tests {
    use super::*;

    const I3_CONFIG: &str = "\
# i3 config file (v4)
set $mod Mod1
font pango:monospace 8
bindsym $mod+Return exec i3-sensible-terminal
bindsym $mod+Shift+q kill
bindsym $mod+d exec --no-startup-id dmenu_run
bindsym $mod+j focus left
bindsym $mod+semicolon focus right
bindsym --release $mod+Left focus left
bindsym $mod+1 workspace number 1
bindsym $mod+Shift+1 move container to workspace number 1
bindsym Mod4+Mod1+x exec nothing
bindsym Mod4+l exec i3lock
bindsym XF86AudioMute exec pactl
mode \"resize\" {
        bindsym $mod+r mode \"default\"
        bindsym Escape mode \"default\"
}
bindsym $mod+r mode \"resize\"
";

    fn chords(keys: &[&str]) -> Vec<Chord> {
        keys.iter()
            .map(|key| match key.parse::<Chord>() {
                Ok(chord) => chord.normal(),
                Err(err) => panic!("{key}: {err}"),
            })
            .collect()
    }

    #[test]
    fn an_i3_config_s_alt_keys_are_read_as_mod_chords() {
        assert_eq!(
            wm_alt_keys(I3_CONFIG),
            chords(&[
                "$mod+Return",
                "$mod+Shift+q",
                "$mod+d",
                "$mod+j",
                "$mod+semicolon",
                "$mod+Left",
                "$mod+1",
                "$mod+Shift+1",
                "$mod+r",
            ])
        );
        // On Super, none.
        let super_mod = I3_CONFIG.replace("set $mod Mod1", "set $mod Mod4");
        assert_eq!(wm_alt_keys(&super_mod), Vec::new());
    }

    #[test]
    fn the_keys_i3tui_binds_too_are_one_issue_with_both_fixes() {
        let found = Environment {
            wm: Some(Wm {
                name: "i3".to_owned(),
                alt_keys: wm_alt_keys(I3_CONFIG),
            }),
            tmux: None,
        };
        let issues = found.issues(&Config::default());
        assert_eq!(issues.len(), 1, "{issues:?}");
        let issue = &issues[0];
        for said in [
            "Alt+Return",
            "Alt+j",
            "Alt+Left",
            "Alt+1",
            "Alt+!",
            "set $mod Mod4",
            "set $mod Ctrl+bracketright",
        ] {
            assert!(issue.contains(said), "{said}: {issue}");
        }
        // Alt+; is no key of i3tui's.
        assert!(!issue.contains("Alt+;"), "{issue}");
        // A prefix for $mod takes no Alt key: nothing clashes.
        let Ok(prefixed) = Config::parse("set $mod Ctrl+bracketright\n") else {
            panic!("reads");
        };
        assert_eq!(found.issues(&prefixed), Vec::<String>::new());
    }

    #[cfg(unix)]
    #[test]
    fn a_fake_i3_answers_get_config_over_its_socket() {
        use std::io::{Read, Write};
        use std::os::unix::net::UnixListener;

        let dir = match tempfile::tempdir() {
            Ok(dir) => dir,
            Err(err) => panic!("a temp dir: {err}"),
        };
        let socket = dir.path().join("ipc.sock");
        let listener = match UnixListener::bind(&socket) {
            Ok(listener) => listener,
            Err(err) => panic!("binds: {err}"),
        };
        let serve = |listener: UnixListener, reply: Option<(u32, Vec<u8>)>| {
            std::thread::spawn(move || {
                let Ok((mut stream, _)) = listener.accept() else {
                    return Vec::new();
                };
                let mut asked = [0u8; 14];
                let _ = stream.read_exact(&mut asked);
                if let Some((kind, body)) = reply {
                    let mut message = b"i3-ipc".to_vec();
                    let length = u32::try_from(body.len()).unwrap_or(0);
                    message.extend_from_slice(&length.to_ne_bytes());
                    message.extend_from_slice(&kind.to_ne_bytes());
                    message.extend_from_slice(&body);
                    let _ = stream.write_all(&message);
                }
                asked.to_vec()
            })
        };
        let body = serde_json::json!({ "config": I3_CONFIG }).to_string();
        let server = serve(listener, Some((GET_CONFIG, body.into_bytes())));
        assert_eq!(ask_wm(&socket).as_deref(), Some(I3_CONFIG));
        let asked = server.join().unwrap_or_default();
        let mut expected = b"i3-ipc".to_vec();
        expected.extend_from_slice(&0u32.to_ne_bytes());
        expected.extend_from_slice(&9u32.to_ne_bytes());
        assert_eq!(asked, expected, "GET_CONFIG, no payload");

        // A reply of another type, or none at all, is nothing.
        for reply in [Some((1, b"{}".to_vec())), None] {
            let _ = std::fs::remove_file(&socket);
            let listener = match UnixListener::bind(&socket) {
                Ok(listener) => listener,
                Err(err) => panic!("binds: {err}"),
            };
            let server = serve(listener, reply);
            assert_eq!(ask_wm(&socket), None);
            let _ = server.join();
        }
        // No socket there: nothing, at once.
        let _ = std::fs::remove_file(&socket);
        assert_eq!(ask_wm(&socket), None);
    }

    #[test]
    fn tmux_s_version_reads_with_or_without_a_letter() {
        assert_eq!(tmux_version("tmux 3.5a\n"), Some((3, 5)));
        assert_eq!(tmux_version("tmux 3.2"), Some((3, 2)));
        assert_eq!(tmux_version("tmux next-3.6"), Some((3, 6)));
        assert_eq!(tmux_version("tmux master"), None);
    }

    #[test]
    fn a_slow_escape_and_extended_keys_off_are_said_with_their_fixes() {
        let old = Tmux {
            escape_ms: Some(500),
            version: Some((3, 4)),
            extended_keys: Some("off".to_owned()),
            extended_format: None,
        };
        let issues = old.issues();
        assert_eq!(issues.len(), 2, "{issues:?}");
        assert!(
            issues[0].contains("set -sg escape-time 10"),
            "{}",
            issues[0]
        );
        assert!(
            issues[1].contains("set -s extended-keys on"),
            "{}",
            issues[1]
        );
        assert!(!issues[1].contains("csi-u"), "3.4 has no format");
        let new = Tmux {
            escape_ms: Some(10),
            version: Some((3, 5)),
            extended_keys: Some("on".to_owned()),
            extended_format: Some("xterm".to_owned()),
        };
        let issues = new.issues();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(
            issues[0].contains("set -s extended-keys-format csi-u"),
            "{}",
            issues[0]
        );
        let set = Tmux {
            extended_format: Some("csi-u".to_owned()),
            ..new
        };
        assert_eq!(set.issues(), Vec::<String>::new());
        // Before 3.2 there are no extended keys to turn on.
        let older = Tmux {
            escape_ms: Some(0),
            version: Some((3, 1)),
            ..Tmux::default()
        };
        assert_eq!(older.issues(), Vec::<String>::new());
    }
}
