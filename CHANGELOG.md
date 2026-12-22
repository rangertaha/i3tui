# Changelog

## Unreleased

### Breaking changes

- The menu's drop-downs are drawn with the Menu component: a click on an item picks it, the wheel over one moves its cursor. The bar's titles and the line that teaches each item's command are drawn as before.
- Menu: things to do, each with its key at the right and a letter underlined to pick it by, one opening another (`MenuItem::more`), the current one bold and one not to be picked dimmed. Its own examples, tests and docs page.
- The menu's search is drawn as components, as the other finders are: every finder now draws through one view.
- A chooser opened as a finder is drawn as components, as help and the picker are; its chips keep their tones. The dropdown under a cell is drawn as before.
- `ListItem::chip(word, variant)`: a word before a row's text on the variant's colour, every chip as wide as the widest.
- The picker is drawn as components, as help is: its rows by the prompt, a pane's last screen or the row's lines beside them; a click picks a row or a tab, the wheel moves the row on.
- Help is drawn as components: a Card for its prompt, a List for its rows, the tab strip, a preview beside them. A click picks a row or a tab, the wheel moves the row on, and `client.selected` still colours the row you're on.
- `ListItem::detail(text)`: a word or two at a row's right, muted, giving way on a narrow row.
- Config: `[keys.<kind>]` gives every component of a kind other keys for its actions, `[components.<id>.keys]` one component alone; the app sets them on its kernel and again on `:reload`. Components name their actions in `KEYS` as `KeyAction`s (`keys_of` and `KeyHelp` are gone: `Kernel::focused_keys` lists the focused component's keys, as remapped). A tiling pane of components lists them in help; `ComponentPane::with_keymap` remaps them.
- Kernel: a `Keymap` gives components' actions other keys, for every component of a kind or one by its id (`Element::keys_id`). A component names its actions and keys in `Component::KEYS`; the kernel translates a key before the component's handlers hear it, and a key a remap took away goes on to what's around. `Kernel::focused_keys` lists the focused component's keys as remapped.
- `List::from_bottom(true)`: its rows run up from the bottom, the first on the last line, Up going to the next, as a finder lists its matches over its prompt.
- A host sets the value of every component that has one, not only `Input`: `Textarea`, `Range`, `Check`, `Switch`, `Radio`, `Select`, `Tabs`, `ButtonGroup` and `List`, each showing whichever changed last, its own value or the host's.
- A linked app tells its host the keys of the component with the focus, and the host lists them in the pane's help. New `PaneNotes`, where components in a tiling pane tell it their keys, and `Kernel::focused` is public.
- Terminal answers a program asking for its colours (OSC 10, 11 and 4) with the theme's text, ground and sixteen named colours, so editors and prompts pick their look from the theme.
- `Terminal::sets(remote)`: what the app sets in its linked program, by id, is sent to it as it's set. Building without the terminal feature passes clippy again.
- Twenty-five more built-in themes, the scenes: `harbor`, `ember`, `moss`, `dusk`, `glacier`, `saffron`, `orchid`, `slate`, `ink`, `cinder`, `lagoon`, `aurora`, `copper`, `midnight`, `pine`, `nebula`, `rust` and `cobalt` on a dark ground, `paper`, `linen`, `chalk`, `sand`, `mint`, `frost` and `blossom` on a light one. Every text colour reads at 4.5:1 or more on its ground and bands, every line at 3:1.
- `Drawer::push(true)`: it pushes the content aside as it slides in, squeezing it into what's left, instead of sliding over it. Example `drawer/push.rs`.
- `Remote`: what's set of components from outside, by id: a value (an `Input`'s so far), the focus, or hiding. A linked app takes its host's `set` messages through it. A component wrapped for autofocus, disabling or an id now passes on what its card lends, so with `Border::Auto` it still draws no box of its own inside the card. New `Cx::focus_asker` asks for the focus without watching it.
- `Terminal::linked(true)`: the program, an i3tui app, joins the Terminal over a socket of its own (`I3TUI_LINK`), draws in the app's colours and look, puts its title and status on the border, and its components' events come out of the Terminal's `on_event`. Program panes from the picker are linked.
- An app shown by another joins it: `--link ADDRESS`, `I3TUI_LINK` or `App::builder().link(..)`. It takes the host's colours and look, sends every component's events up the link, pings while quiet, and joins again as the same run when the host comes back; events that come while it's down are dropped. New `EventTap` hears every component below it, `Theme::role_colours` and `with_role_colours` carry a theme across, and `Cx::peek_context` reads a provider without depending on it.
- New crate `i3tui-link` (`i3tui::link`): the link between an app and a program it shows as its own, JSON lines over a unix socket or TCP. The messages as types (an unknown `type` is left), the protocol version check, `--link` and `I3TUI_LINK`, a listener that takes over a dead host's socket, and the waits to join again.
- Programs as root: `bin PATH sudo` and `sudo NAME` mark programs to run through sudo, and so does a file only root may run. Terminal's new `.as_root(true)` runs one with `sudo -A`: when sudo wants the password a password field comes up, what's typed goes to sudo through a pipe and is kept nowhere, and nothing typed reaches the program while it's up. No field when sudo still remembers.
- Programs: every program in the `bin/` beside the app, and in each folder a config `bin PATH` line names, is listed in the picker's new Programs tab; picking one, or `program NAME`, runs it in a new pane, in a terminal with a progress bar until it first writes. A saved session opens its program panes again.
- Terminal: `.loading(label)` shows a progress bar, its label in it, until the program first writes; it goes when the program ends or fails first.
- `make screenshots` in an example folder saves its PNGs in `target/screenshots/` and no longer writes them into the docs; the docs pages list each example and how to run it, without pictures.
- List: `ListItem::marked(places)` draws the characters at those places bold in the accent, the letters a search matched, as the finders mark them.
- The question before closing a pane (`confirm_kill on`) is drawn and answered by components hosted on the command line: chrome components now take keys and answer tiling through an outbox.
- The leader's keys, and a pane's keys pending, show in a Drawer that slides up above the command line, drawn as components: tiling's chrome can now host components (`i3tui-tiles` depends on `i3tui-components`, which moves below it in the crate layers).
- Drawer: a panel that slides in from an edge of its own area, over the content there, by a share of it (`.share(40)`). It takes the focus as it opens; a click outside it, the focus leaving it or `Esc` calls `on_close`, and it slides as a List's levels do, not at all with reduced motion. Examples in `examples/drawer/`.
- Accordion: the title you're on is drawn as the row you're on in any list, on the cursor's ground, not reversed (reversed on the terminal's own colours it filled the row with white).
- Every component has `id`, `autofocus`, `disabled`, `on_event` and `events_to` from the shared options. Its id is the one given, else its path in the tree. Disabled, it's dimmed and takes no keys or clicks, Tab still passing; Button keeps its own look for it. `on_event` gives one `ComponentEvent` (`{id, event, value}`) for every component, and `events_to` writes them as JSON lines; Accordion, Alert, Breadcrumb, Button and ButtonGroup send theirs, the rest listed until their pass.
- `KeyHelp`, `Name::KEYS` and `keys_of(name)`: the keys a component takes, found by the name the focused path has, for help. Accordion, Alert, Breadcrumb, Button and ButtonGroup list theirs.
- The contract adds values (`.value` or `.selected` beside `on_change`), focus and keys, and the event stream; `contract!` also checks that disabled a component takes nothing and that `autofocus` gives it the focus.
- Renamed to the contract's events: Accordion `on_toggle` is `on_change`, Alert `on_dismiss` is `on_close`, Breadcrumb `on_select` is `on_submit` (it fires on a click or Enter). DataTable's own `autofocus` is the shared one.
- The component contract (docs/extend/contract.md): one builder shape, the options every component shares and what each takes, and a fixed set of event names (`on_press`, `on_change`, `on_select`, `on_submit`, …). `tests/source_rules.rs` checks it; the 16 event names from before it are listed with what each becomes, and the list only shrinks. Each component's own tests check it too: `contract!("NAME", …)` in `tests/NAME.rs` (tests/support/contract.rs) tests its source and that hidden it draws nothing; `source_rules` fails for a component test file that doesn't call it, the ones from before listed until their pass.
- `i3tui-script`: Rune scripts drawing panes with a `ui` module (text, rows, cols, card, gauge, progress, busy, sparkline, list, table, buttons), clicks and keys back to the script, each call within an instruction budget. A script's `main` gives a pane whose closures share its state, as imux's scripts do; or it has top-level `render`, `click` and `key`. An example for each part and four whole scripts (counter, deploy, hosts, todo).
- Rune with i3tui's patches is vendored as `i3tui-rune` (`vendor/`), moved from imux; `make test` runs its budget tests.
- `branch_seen(dir)`: the git branch as last read on its own thread, safe while a frame is drawn; `branch_of` reads files there and then.
- `Manager::is_open`, `Manager::close_chooser` and `Manager::view_stale`, for a host with several views of one session (imux): whether a pane or place is open, closing the chooser over a host's own list by its key, and whether a swapped-out view has something new to draw.
- A button's first and last cells are `[` and `]` over its colour, `[Save]`, so it reads as a button on any ground.
- A config binding on `Ctrl+3` is refused with what to bind instead: a terminal without the kitty protocol sends it as Escape, so it never fired.
- `Table` is now `StreamTable`: rows streamed in from scripts, services, plug-ins, stdin or channels. `Table` still names it, deprecated, until the next release.
- The `i3tui-widgets` crate is gone. Use the components in `i3tui-components` instead. To show them in a tiling pane, put them in a `ComponentPane`.
- The facade's `widgets` module is gone, and so are its `widgets`, `markdown` and `passphrase` features. `highlight` and `images` now turn on the components' own.
- `Ladder::source(feed)` is now `Ladder::feed(feed)`. `Ladder::source` takes a source's name.
- `keys simple` binds i3's Alt keys again: `Alt+h j k l` focus, `Alt+b` splits, `Alt+f` goes full screen, `Alt+c` opens the pane's settings, `Alt+d` the launcher. A shell pane keeps readline's Alt keys while you type in it instead: `Alt+b f d Backspace . u l c t y`. From a shell, move the focus with `Alt+arrows`, and reach the rest with `Ctrl+]` or `Alt+o`. `keys i3` works the same way in INPUT. A kind of pane's own block takes a key back: `pane "terminal" { bindsym $mod+f fullscreen toggle }`.
- `SHELL_KEYS_LEFT` and `I3_SHELL_KEYS` are gone. `SHELL_ALT_KEYS` lists the keys a shell pane keeps.
- `Ctrl+4`, `Ctrl+5`, `Ctrl+6`, `Ctrl+7`, `Ctrl+/`, `Ctrl+@` and `Ctrl+2` read as `Ctrl+\`, `Ctrl+]`, `Ctrl+^`, `Ctrl+_`, `Ctrl+_`, `Ctrl+Space` and `Ctrl+Space`, the keys that send the same byte. A line that binds one of the first spellings is listed in `:config issues`. `Alt+Ctrl+i`, `m` and `[` read as `Alt+Tab`, `Alt+Return` and `Alt+Escape`.
- `KeyCode` has an `Insert` key. A `match` on `KeyCode` with no `_` arm needs one for it.
- Times with an offset or in epoch milliseconds now show in your zone, not as sent, in table and list time columns, logs, charts and notifications. Charts read epoch seconds in your zone, not UTC. Set `timezone UTC` to see UTC.
- The tiling `Theme` has a `zone` field: a `Theme { .. }` written out in full needs it.

### Changes

- A `DataTable`'s search and filter line edits as an input box does (Backspace or Ctrl+H, the arrows, Home, End, Ctrl+W/U/K, undo, paste); its headings are upper case unless `.upper_headings(false)`, and `.autofocus(true)` gives it the keys at once.
- A `DataTable` keeps the rows shown, dimmed, while its source works out a new order, and `MemorySource` orders only as far as the pages asked for.
- `DataTable` asks its source to sort (`s`, or a click on a heading), filter (`f`) and search (`/`), so millions of rows are ordered where they live.
- `DataTable`: rows that live in a service, fetched a page at a time in the background as you scroll, through a `DataSource` (query, update, insert, delete). `MemorySource` keeps rows in memory and answers as a service would.
- `make screenshots` in a component's example folder takes a real terminal's picture of each example and puts them in the component's docs page.
- Alert's Light and Dark variants draw the mark, word and message in what reads on their ground; on Light they were light on light.
- A folded Breadcrumb's `h` and `l` step over the items folded into `…`, so Enter no longer picks one you can't see.
- An Accordion that opens one section at a time says the section it closes closed, before the one it opens, so `on_toggle` tells which are open.
- Each component gets a folder of examples, `crates/i3tui-components/examples/NAME/`, with a Makefile to run them; `make preview C=NAME E=WHICH` runs one from the top. Accordion, Alert and Badge have theirs.
- A provider read by layouts keeps only the containers still mounted, so one over containers that come and go no longer grows its list.
- A Stepper moved on by code marks the steps before it done, and a linear one lets you go back to them.
- A DatePicker given a new date by code opens its calendar on that date's month.
- A multi Select given fewer options drops the picks past them, so the count is right and none comes back when the options grow.
- A countdown reaching zero starts its flash in the frame it gets there, so a frame drawn again at that moment (a resize, say) no longer hides the digits.
- A `timezone` setting: `local` (the default), `UTC`, an offset such as `+05:30`, or a named zone such as `America/New_York`. Times sent with their offset, or as epoch milliseconds, show as the clock reads them there, and so do the bar clock and what counts as today. Times with no offset, and dates alone, show as sent. Components hosted outside tiling take a `Zone` from a `Provider`.
- The crates came over from ctm in imux as i3tui-core, i3tui-tiles, i3tui-widgets, i3tui-data and i3tui-app. The widgets have since given way to components.
- The design docs: kernel, layout, components, forms, FDC3, Rune, and seven example apps.
- `app_key Ctrl+bracketright`, on by default: `Ctrl+]` opens the leader from any mode, a shell pane too, and works through tmux, ssh and i3. Twice sends `Ctrl+]` to the program. `Ctrl+] Esc` goes to COMMAND. `app_key none` turns it off.
- With a prefix for `$mod` (`set $mod Ctrl+bracketright`), the prefix twice sends it to the program once.
- At start on Linux, i3tui asks i3 or sway for its config over its IPC socket. If it binds Alt keys i3tui binds too, `:config issues` lists them with two fixes. Inside tmux it reads `escape-time` and the extended keys options, and lists the tmux.conf lines that make Esc quick and let Ctrl+Shift and Alt+Esc through.
- A terminal in a tiling pane sends the program the Alt keys tiling hands on, `Alt+b` as `ESC b`; before, it dropped them. The pane gives its tree `HandedKeys` to say so.
- A terminal sends keys held with Shift, Alt or Ctrl as xterm does, `Ctrl+Left` as `ESC [1;5D`, and sends `Insert`.
- A field shows a wide letter under the cursor at its right edge, and an editor row is never a cell wider than its room.
- `Shift+Tab` leaves a tag input with chips, as `Tab` does the other way. `Left` from the start of the field steps onto the chips.
- A terminal's search marks, `n`, `N` and a visual yank land on the right columns after an emoji with a skin tone or a family on the line, as the screen draws them.
- A FileBrowser made with `.view(View::Tree)` shows its tree from the start; before, it was empty until you switched views. In the tree, `zh` shows or hides dotfiles in folders open already, and `r` reads every folder again with open ones kept open and the cursor on the file it was on, where before it closed them all.
- `List::keep_last(n)` and `Table::keep_last(n)` keep only a feed's newest `n` rows, the oldest dropped together once a sixteenth more have come. Without it, rows past 100,000 are refused as before. `make bench` times it beside a full table refusing rows.
- A Table waiting on its live feed's first line shows a moving run of heavy line on its top border, then how long the load took, `loaded in 412 ms`, for three seconds.
- A Table with a time column and no sort asked for is newest first, as a List is, each new row going to the top as it comes. Before, it kept the order rows came in. A sort you choose still holds between resorts.
- A table keeps its rows' places counted from a start that moves, so a row added at the top of a sorted table, or the oldest dropped from the front, numbers no others again: a newest-first feed of 93,750 rows adds a row in 3.2 µs, not 74, and a batch of the oldest goes in 2.5 ms, not 22.6.
