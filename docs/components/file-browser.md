# File browser

Folders as Miller columns: the parent, the current folder and a preview side by side, like ranger.

## Example

```text
 projects/      │ i3tui/           │ # i3tui
▌i3tui/         │   crates/        │
 imux/          │ ▌ docs/          │ A microkernel for
 exfil/         │   Cargo.toml     │ terminal UIs.
                │   README.md      │
```

```rust
FileBrowser::new(start_dir)
    .preview(true)
    .hidden_files(false)
    .on_open(move |path| open_file(path))
```

## Variants

Every variant takes its colour from the theme's palette. Each one also has a glyph or word, so it reads the same with no colour.

| variant | glyph | use it for |
|---|---|---|
| `Variant::Primary` | `●` | the main thing on the screen |
| `Variant::Secondary` | `○` | something that matters less |
| `Variant::Success` | `✓` | done, saved, healthy |
| `Variant::Danger` | `✗` | failed, removed, can't undo |
| `Variant::Warning` | `!` | needs a look |
| `Variant::Info` | `i` | for your information |
| `Variant::Light` | none | a quiet surface on a dark theme |
| `Variant::Dark` | none | a strong surface on a light theme |

With `NO_COLOR` set, the glyph stays and the border weight carries the rest.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `FileBrowser::new(dir)` | `impl Into<PathBuf>` |  | where it starts |
| `.preview(b)` | `bool` | `true` | the right column previews the selected file |
| `.hidden_files(b)` | `bool` | `false` | dot files shown |
| `.columns(n)` | `u8` | `3` | how many columns at `Lg` and up |

## Responsive

Three columns at `Md` and up, two at `Sm` (no parent), one below. Folders are read off the UI thread; a slow disk shows a Placeholder, never a frozen screen.

## Keys

| keys | does |
|---|---|
| `j`, `Down` | the row below |
| `k`, `Up` | the row above |
| `g g`, `Home` | the first row |
| `Shift+g`, `End` | the last row |
| `Ctrl+d`, `Ctrl+u` | half a page down, up |
| `PageDown`, `PageUp` | a page down, up |
| `l`, `Return` | into it; a file, opened |
| `h` | up a level |
| `r` | read it again |
| `z h` | hidden files shown, or not |

## Events

| callback | gets | when |
|---|---|---|
| `on_open` | `&Path` | a file was opened |
| `on_select` | `&Path` | the cursor moved |

## Accessibility

No meaning rests on colour alone: the variant's glyph or word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `miller` and `preview`.
