//! The files and text components at random sizes from 0x0 up, given
//! random text (empty, huge, emoji, CJK, control characters) and random
//! keys, clicks and wheel steps, checked as `fuzz.rs` checks the rest.

mod fuzzing;

use fuzzing::{Allow, config, run, run_with, script, text};
use i3tui_components::{
    Diff, Editor, Entry, FileBrowser, FileViewer, History, Kind, LogView, Terminal,
};
use i3tui_kernel::{Cx, Element, component};
use proptest::prelude::*;

proptest! {
    #![proptest_config(config())]

    #[test]
    fn log_view(lines in prop::collection::vec(text(), 0..40), s in script()) {
        let lines = lines.into_iter().enumerate().map(|(i, l)| {
            let level = ["ERROR", "WARN", "INFO", "DEBUG", ""][i % 5];
            format!("2026-12-19T12:00:00Z {level} {l}")
        });
        run(LogView::new(lines).into(), s)?;
    }

    #[test]
    fn diff(a in prop::collection::vec(text(), 0..20), b in prop::collection::vec(text(), 0..20), side in any::<bool>(), s in script()) {
        let mut d = Diff::strings(a.join("\n"), b.join("\n"));
        if side {
            d = d.layout(i3tui_components::Layout::Split);
        }
        // Open: the rows' window can move the cursor's row in view after a
        // resize there and back.
        run_with(d.into(), s, Allow { crossing: true, ..Allow::default() })?;
    }

    #[test]
    fn editor(lines in prop::collection::vec(text(), 0..20), vim in any::<bool>(), s in script()) {
        run(Editor::new(lines.join("\n")).vim(vim).into(), s)?;
    }

    #[test]
    fn terminal_output(parts in prop::collection::vec(text(), 0..20), s in script()) {
        let mut bytes = Vec::new();
        for p in parts {
            bytes.extend_from_slice(p.as_bytes());
            bytes.extend_from_slice(b"\x1b[1;31m\x1b[2K\x1b[10;200H\x07\r\n");
        }
        run_with(Terminal::output(bytes).into(), s, Allow { crossing: true, ..Allow::default() })?;
    }

    #[test]
    fn history(entries in prop::collection::vec((text(), 0u8..4, any::<i32>()), 0..20), s in script()) {
        #[derive(Clone, PartialEq)]
        struct Given(Vec<Entry>);
        fn shown(cx: &mut Cx, given: &Given) -> Element {
            let given = given.0.clone();
            let store = cx.use_state(move || given);
            History::of(&store).now_at(1_800_000_000).into()
        }
        let entries = entries.into_iter().map(|(t, k, at)| {
            let kind = [Kind::Command, Kind::Line, Kind::Paste, Kind::Snippet][usize::from(k)].clone();
            Entry::new(kind, t).at(i64::from(at)).exit(at % 3)
        }).collect();
        // Open: the cursor's row in view can move after a resize there and
        // back.
        run_with(component(shown, Given(entries)), s, Allow { crossing: true, ..Allow::default() })?;
    }

    #[test]
    fn files(names in prop::collection::vec(text(), 0..12), body in text(), view in 0u8..6, s in script()) {
        let dir = tempfile::tempdir().map_err(|e| TestCaseError::fail(e.to_string()))?;
        for (i, n) in names.iter().enumerate() {
            let name: String = n.chars().filter(|c| *c != '/' && *c != '\0').take(60).collect();
            let path = dir.path().join(format!("{i}{name}"));
            if i % 3 == 0 {
                let _ = std::fs::create_dir(&path);
            } else {
                let _ = std::fs::write(&path, &body);
            }
        }
        let file = dir.path().join("view.md");
        let _ = std::fs::write(&file, format!("# {body}\n\n{body}\n"));
        let root: Element = match view {
            0 => FileViewer::new().path(&file).into(),
            v => {
                use i3tui_components::View;
                let view = [View::List, View::Tree, View::Navigator, View::Columns, View::Folder][usize::from(v - 1) % 5];
                FileBrowser::new(dir.path()).view(view).home(dir.path()).into()
            }
        };
        // A folder or a file is read again after a resize, so the view
        // may show `reading…` for a frame.
        run_with(root, s, Allow { reading: true, crossing: true })?;
    }
}
