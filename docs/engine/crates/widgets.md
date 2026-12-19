# i3tui-widgets

Ready-made widgets for i3tui, drawn in i3tui's theme by role. Each is a
model and a view: the model takes keys and data and is tested without a
terminal or a clock (the time it is drawn at is handed to it), and the
view draws it. Most also come as an i3tui `Widget`: a part of a pane, with
its keys, that `WidgetPane` makes a pane of its own.

```rust
use i3tui_tiles::Theme;
use i3tui_tiles::widget::{Widget, WidgetPane};
use i3tui_widgets::list::{List, ListModel};

let model = ListModel::new(vec!["name".to_owned(), "born".to_owned()]);
let list: Box<dyn Widget> = Box::new(List::new(model, Theme::default()));
let pane = WidgetPane::new("people", list);
```

A component's registry (`Components::create`) hands that pane back for
a name, and `open people` opens it. [Making a UI, step by
step](../tutorial.rst) builds an application from these; every
widget below is also live in the gallery:

```text
make example NAME=gallery            # every widget, a tab each
make example NAME=gallery TAB=tree   # open on one
```

Its tabs run down the left: `Alt+j` and `Alt+k` go tab to tab, `?`
lists the focused widget's keys, `:q` quits. The code under each
picture below is the gallery's own
(`crates/i3tui-app/examples/gallery/parts.rs`), with `theme` a
`Theme::default()`. The pictures are drawn by i3tui itself (`make
shots`), and the key tables are read from each widget's keymaps, so
neither can say other than the code does.

The features: `markdown` (on by default) reads CommonMark in the
reader; `highlight` colours text by its language (syntect); `images`
draws images in a preview (ratatui-image); `passphrase` keeps the login
screens' passphrases as Argon2 hashes.

A widget's cursor and the top of its view are held by their item's key
(`selection::Selection` and `Viewport`), not by place. Rows sent, gone
or sorted leave the cursor on its item and the view where it was; when
the item goes, the cursor lands near where it was. Text is
measured, cut and padded in terminal cells by `i3tui_tiles::text`, so
wide letters, emoji and combining marks line up, and a cut never splits
one.

## The widgets

Each has a page of its own under [UI Components](../../components/index.md): its picture, how to make it, its keys.

- **Lists and records**: [list](../components/list.md), [fields](../components/fields.md), [inspector](../../components/inspector.md), [table](../../components/table.md)
- **Choosing and entering**: [choices](../components/choices.md), [form](../components/form.md), [inputs](../components/inputs.md), [textarea](../components/textarea.md), [date](../components/date.md), [range](../components/range.md), [buttons](../../components/buttons.md)
- **Trees and text**: [tree](../../components/tree.md), [browser](../components/browser.md), [reader](../components/reader.md), [log](../components/log.md)
- **Charts and readings**: [chart](../../components/chart.md), [candles](../../components/candles.md), [ladder](../components/ladder.md), [sparks](../../components/sparks.md), [timeline](../../components/timeline.md)
- **Work going on**: [tasks](../components/tasks.md), [progress](../../components/progress.md), [spinner](../../components/spinner.md), [clock](../components/clock.md), [toasts](../components/toasts.md)
- **Dialogs and screens**: [dialog](../components/dialog.md), [Login](../components/login.md)
- **Panes described as JSON**: [spec](../components/spec.md)
