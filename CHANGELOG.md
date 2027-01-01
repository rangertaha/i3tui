# Changelog

## Unreleased

### Breaking changes

- Tiling: `$mod` with a digit always goes to that workspace, as in i3. Pressed within a second of another one it went to a child of the node reached (`$mod+1 1 1`), so `$mod+2` then `$mod+1` stayed on workspace 2. VISUAL's digits (`$mod+1`, then `v 1`) go to a child.
- Kernel: `h j k l` and the arrows walk the tree, as i3 moves between its containers. What the focused component has no use for, and a move at its edge, `j` on a list's last row say, goes up to the first container with something that way and down into it, to where the focus last was. On a row of tabs `j` goes into the tab and `k` to what's above. `Alt-h/j/k/l` and `Kernel::focus_toward` go the same way now, and no longer to something that isn't level with the focus. `Handled::edge()` and `Handled::stay()` say it for a component of your own.
- i3tui-tiles: `widget::blocks`, the parts of a terminal that shows its commands in blocks: `BlockHead`, `LabelledRule`, `PromptBox` and `Completions`, drawn with the theme and no component tree, as `Timer` is.
- DataTable: visual mode, as a StreamTable's. `v` chooses rows as you move, `y` copies them, `Enter` picks them with their keys in `values.chosen` and cells in `values.cells`, `Esc` lets them go. Chosen rows on pages not here are said and fetched, never left out. `v` selected a block of cells before: that's `Ctrl+V` now, still `select-cells`, and `y` is remapped as `yank`, no longer as `copy`. `on_event` and `events_to`, which never sent anything, now give a StreamTable's `TableEvent`s: `pick`, `copy` and `mode`.
- StreamTable: says `KeyMode::Visual` while visual mode is on, for `cx.use_key_mode()`.
- Footer: a line to type in, as nvim's command line. `:` opens it from anywhere in the app (`open_on` picks other keys, `/` for a search say), typed in as its first character; `Enter` sends it to `on_submit`, `Esc` or rubbing it all out closes it (`on_cancel`), and focus goes back where it was. It takes the row up to the next side, shows `placeholder` while empty, and `value` sets it from outside; `on_change` hears each edit.
- Kernel: `Element::on_key_unhandled` hears keys nothing on focus's way took, the focused container, its parents and Tab, before the modules' keymaps, each shown container in tree order until one takes it. A key that belongs to the whole app, while a focused input still types it.
- `Drawer::on_close` and `Menu::on_close` are given why, a `CloseReason`, as `Popover`'s and `Modal`'s are: `Esc`, or for a Drawer `Outside` (a click outside it or the focus leaving it). `.on_close(move || …)` becomes `.on_close(move |_| …)`. `on_event` hears `close` with `"esc"` or `"outside"`; a Menu's close now reaches `on_event` too.
- `Autocomplete`, as MUI's: a text field whose options narrow as you type, fuzzily, the matched letters lit, picked with the arrows, `Enter` or a click. `.free_solo(true)` takes whatever is typed, `.multiple(true)` makes each pick a chip (Backspace with nothing typed takes the last), and options can be asked for as you type, from code (`.load(f)`, answered later through a `Reply` from any thread) or from a runtime source (`.source(name)`, `{"query": …}` out, `{"options": […]}` back), with a `Loading…` row until they come. `Suggestion::group` lists options under headings. A host sets its value by id. Its tests, examples and docs page.
- `Modal` is now the base of what floats, as MUI's is: its child over a backdrop (`Backdrop::Dim`, `Clear` or `None`), focus kept inside and given back, `on_close(CloseReason)` on `Esc` or a click away. The dialog it was is `Dialog` (`Modal::new(msg)` is now `Dialog::new(msg)`, `ModalSize` is `DialogSize`), built on it, its `Esc`, `y` and `n` now remappable under `[keys.dialog]`.
- i3tui-menu's drawer has FDC3 tabs: Apps (the app directory's, opened through the desktop agent or started when none runs), Intents (raised with what's typed after a `:` as the context) and Channels (the agent's user channels and what each holds; a pick prints the id, or broadcasts what's after the `:`).
- `EdgeChart` in i3tui-charts: names in two columns and the weighted edges from the left ones to the right ones drawn between them, a heavier edge as a thicker line; the name under the cursor or the mouse lights its edges and the names at their ends.
- A host sets TagInput's tags (a list, or one line with commas), DatePicker's day (`"2026-12-22"`, or two for a range, the calendar going to it) and Stepper's step by its place, as it sets the other value components'.
- `i3tui-menu`: Ctrl+O slides a drawer over the list, with its own search line and four tabs, Tab between them: Programs (the applications in .desktop files, then the rest of `$PATH`), i3tui (the programs in `bin/` beside the menu and in `[menu] programs`), Snippets (`[snippets]` in `~/.config/i3tui-menu/config.toml`, or `-config PATH`, printed when picked) and History (past picks, kept in `~/.local/state/i3tui-menu/history`, then the zsh and bash histories). Esc slides it away. The run mode now lists the programs picked often and lately first.
- FDC3: a desktop-wide agent. `i3tui_fdc3::Agent` keeps the user channels, every channel's newest contexts, each app instance's listeners, intent handlers, raises and the app directory, with no kernel: a host feeds it lines and delivers the `Effect`s it gives back, and `command` answers the `fdc3.*` methods imux's `imux fdc3` names. Its wire is `i3tui_fdc3::protocol`, JSON lines shaped like FDC3's DACP (`broadcastRequest`, `raiseIntentRequest`, `broadcastEvent`, `intentEvent`, …, each answered by its `…Response`), and `Client::connect` reaches it, `None` when no agent runs. The new `i3tui-fdc3-agent` crate is the `i3tui-fdc3` daemon: it listens on `$XDG_RUNTIME_DIR/i3tui/fdc3.sock`, loads `~/.config/i3tui/apps.toml`, starts a directory app's `command` for a raise nothing running takes and holds the raise for it 30 s, and has `broadcast`, `raise` and `listen` for scripts. The `Fdc3` module keeps its contexts in the same store.
- i3tui-tiles: a pane made narrower than its minimum keeps that size through a restore, an undo and a saved layout. `State` has `sized`, and `views_sized` for a host that keeps several views (`View::sizes`, `View::set_sizes`).
- i3tui-tiles: a line longer than its room, typed at `:` or in a finder, shows the part around the cursor. It kept showing its start, so what was typed was off the edge. A click on a dimmed menu item no longer closes the menu, and one on what the host completes a line to puts that in the line; it ran the line as typed. The leader's panel is drawn to its height when its list grows.
- A `default_pane` that cannot be opened (a name mistyped) is said, and the host's default pane opened: `open` failed each time.
- Between two controls as near, an arrow key took either, not the same one each run.
- A DataTable cell changed twice, both refused, showed the first change; a
  refused change was left as a step to undo.
- A FileBrowser's cursor stopped at the first of two names that show the same.
- A Kanban drawn as tabs showed nothing of a collapsed column, and a second
  search filtered nothing until Enter.
- i3tui-tiles: `workspace new` with every workspace in use is said to have
  failed.
- A reload that changes the home mode to COMMAND (`keys i3` put in) no longer
  takes someone typing in INPUT there.
- `floating back` gives a pane the size it had too.
- A date picker left on its clock opens on its days.
- `Candles`: `.last_line(true)` draws a dashed line at the last price (`.last`,
  else the newest close) and marks it on the axis, `.decimals` sets the places
  prices are said with and `.red_up(true)` draws gains red. `Ladder` takes
  `.decimals` too.
- `undo` brings back only what the person closed: a pane a program closed, or
  one whose program ended, no longer comes first.
- What follows a command that takes text is its text said to be the host's too
  (`host msg bob ok, q`).
- A timer in a view not in use ends when it is due.
- A command that takes text, given none, no longer takes what follows it:
  `chat; split h` runs both.
- `Manager::end_waiting_keys` ends a key sequence's wait at once.
- A mistyped `timezone` offset with a letter such as `字` in it is refused. It
  crashed.
- `bin ~/tools` and `bin tools` are read from the config's folder by
  `Config::extend_file` too, and stay so when the config is changed.
- After `import-layout`, `workspace back_and_forth` goes back to the workspace
  that was showing.
- A pane's reading mode takes a count (`3j` in a scrollback). Its digits went
  to VISUAL.
- The explorer puts a name that begins with `~` in quotes: a shell read it as
  the home folder.
- A workspace renamed by hand kept that name when its own line in the config
  changed.
- `Config::extend_file` reads a config file over another config, the lines it
  doesn't use named by their own file and line.
- i3tui-tiles: a pane opened with a name of its own was shown under the label
  of the pane it was opened from, and a layout added always had its first pane
  focused.
- A LogView with every level switched off showed every line.
- A Stepper given fewer steps than the one it was on took neither Back nor
  Ctrl+S.
- A DatePicker took a click on a day out of its range as the nearest in it, and
  kept a range half chosen when its calendar was closed.
- Opening a pane there's no room for started its program before refusing it.
- A workspace's name changed in the config wasn't taken by a layout saved
  before.
- A two-key binding didn't restart its mode's `--timeout`.
- A MenuBar drew a wide title (CJK, an emoji) over itself.
- An Accordion given more sections and one of the new ones to open left it
  closed.
- A Calendar's month showed no cursor on an event under `+N more`.
- A Select alone in a pane opened with no list at some widths.
- A paste goes in an Autocomplete and in a Select's search: it was dropped.
- A Textarea shorter than its text kept no column for the scrollbar, which covered each full row's last character.
- An open list shows an accent written apart and a joined emoji as one character.
- What has the focus stays in sight as its pane gets shorter: a form's field could end up past its edge, typed in unseen.
- A table form's slider and day begin inside their `min` and `max`: one outside was shown held to them and sent as it was.
- A Range reaches its most when no step ends on it.
- A DatePicker's `d`, `w` and `M` keep to its `min` and `max`, and its clock shows the minute it gives.
- A Radio's cursor follows an option chosen from outside.
- The wheel over a pane without the focus goes to its program when that reads the mouse, as over the focused one: it came as arrow keys.
- A paste goes in a List's and a StreamTable's search.
- Textarea and the text editor split a paste at `\r` too, as terminals send it.
- StreamTable: with a `control`, one with no rows takes the keys and shows its headings and bar, so its menu can say why it is empty.
- `Selection::resolve` stays on its row where another has the same key: the picker stuck at the first of two names for one command.
- i3tui-tiles: `Components::last_pane`, what a host does once its last pane closes (ends the session, say). The question `confirm_kill` asks says it when nothing would be left running. `undo` with nothing to undo, or refused, now fails (`Manager::take_failure`), so a script hears it.
- FDC3: `Agent::overhear` and `Agent::started_for`, for a host that runs apps in panes: a pane hears its channel without taking the context an `openRequest` gave the app, which goes to the app in it, whatever name it says hello with.
- DataTable: typed cells. `Column::check` shows `[x]` or `[ ]` and Space or Enter turns it over; `Column::date` takes only a date; `Column::pick(name, options)` is edited by going through its options (Space, the arrows, a letter). Each saves as what it is: `true`, a date, the option. A cell turned over draws at once, a second turn sent as it shows.
- `i3tui-status`: i3status for i3bar. The i3bar protocol with clicks and its stop and cont signals; `time`, `cpu`, `memory`, `disk`, `load`, `network`, `battery` and `temperature` blocks read from /proc and /sys, with thresholds in the theme's colours; `script` blocks run on an interval or kept running, an argv list started through the runtime, clicks passed as i3blocks passes them; i3's `workspaces`, `window` and `mode` on its events. Each a `[[block]]` in `~/.config/i3tui-status/config.toml`. `--tui` shows them as a StatusLine in a terminal.
- Workspaces, Windows and Mode watch i3 or sway through the `i3:` source. Workspaces: a chip each in output order, the focused one lit, an urgent one in `danger`, a click or Enter switching to it, `.output(name)` for one output. Windows: a List of the windows by workspace from the tree, asked again on each window event, the focused one marked, Enter or a click focusing it; the tree walk is `i3tui_components::i3::windows_in`, which `i3tui-menu` now uses too, and its `Window` says whether it has the focus. Mode: the binding mode as a Badge, nothing in the default mode. With no i3 each shows its empty state and its source badge. Each with its tests, example and docs page.
- An i3 and sway IPC client in `i3tui-runtime` (`i3tui_runtime::i3`, unix only): commands with each one's outcome, the workspaces, tree, outputs, marks, binding modes and state and version, and events to subscribe to, kept as JSON so sway's fields come through. As a source, `i3:` (or `i3:/path`) feeds each event on its topic (`i3/workspace`, `i3/window`, `i3/mode`, …), the workspaces and outputs as rows, and takes `{"command": …}` and `{"get": …}` back; it connects and subscribes again after an `i3-msg restart`. `make i3-nested` checks it against a real i3 in Xephyr, locally.
- DataTable: `RestSource` (feature `rest`, HTTPS by ring with `rest-tls`) asks a REST service for its rows, `GET /rows` with the sort, filters, search and window, `PATCH`, `POST` and `DELETE` for edits; an error is its status and the service's word on it. The new `i3tui-serve` crate serves any `DataSource` by the same contract, read from one place, `i3tui_components::rest`. Example `data_table-rest`.
- Divider, Footer and Link, after MUI's. Divider: a line across or down, muted or strong, inset or full, with words at its start, centre or end. Footer: the Navbar's counterpart at the bottom, text and links at the left, centre and right, key hints, a small line under it; the right gives way first, then the centre. Link: underlined text that Enter or a click follows, its URL in a tooltip while focused. Each with its tests, example and docs page.
- Kernel: `Browser`, a context a component puts a URL in for the system's browser, given by apps and tiling panes as `Clipboard` is: an app's run loop opens it, a pane hands it on as `Outcome::Browse`. Link opens through it. The test `Terminal` keeps what was opened (`browsed()`).
- Charts: a new `i3tui-charts` crate, its `FinanceChart` drawing bars as lightweight-charts does, in cells: candlesticks, OHLC bars, lines, areas, baselines, histograms and volume in stacked panes on one time scale that pans, zooms and follows the newest bar, price scales fitted to the bars in view (log too) with the last price on the axis, a crosshair on the mouse or the keys with a legend, markers and price lines, and live bars from a `Live` handle, a feed or a source. The components crate's `extend` module has what a component crate needs. Its own tests, examples and docs page.
- `i3tui-menu`: dmenu in a terminal, with rofi's modes. Lines from stdin, the one picked on stdout, 0 when picked and 1 on Esc; `-p`, `-l`, `-i`, `-c`, `-b`; `-show` and `-modi` with Tab between the modes; `run` runs a program on `$PATH`, and `window` lists the i3 or sway windows and focuses the one picked. Piped stdin works: the keys come from `/dev/tty` and the menu draws there, stdout kept for the answer.
- DataTable: Shift and the arrows select a block of cells: `y` copies it as tab-separated lines, a paste starts at its top left, `Ctrl+D` fills it down and Delete empties it, each one undo step.
- DataTable: `o` adds a row and `D` or Delete deletes one, asked first; both are fetched again and taken back by `Ctrl+Z`. A note under the rows now sits beside where you are, not in its place.
- DataTable: `y` and `Ctrl+C` copy the cell, `Y` the row as tab-separated text; a paste fills cells from the cursor's, a row saved at a time; `Ctrl+Z` and `Ctrl+Y` undo and redo saved changes. `on_copy` too.
- Kernel: `Clipboard`, a context a component puts text in for the system clipboard. Apps and tiling panes provide it: an app's run loop sends it by OSC 52, a pane hands it on as `Outcome::Copy`. The test `Terminal` keeps what was copied (`copied()`).
- DataTable: `.editable(true)` edits cells in place: Enter, F2 or `i` edits, Enter, Tab or the arrows save it to the source as you leave it, Esc leaves it. A refused change goes back, its cell red, with why under the rows; a number column takes only numbers. New `edit` example.
- List: each level slides in and out in a Drawer of its own, in place of its own slide; a Drawer shown open slides in as it first shows.
- Drawer: `.cells(n)` for an exact size, `.passive(true)` to leave the focus and clicks to the content, `.bare(true)` for no frame.
- `Manager::set_keymap`: an app's key remaps reach the components in tiling panes, those open and those opened after (the tiles `Component` trait gains `set_keymap`).
- Each component's page lists its actions: the keys of each and the `[keys.<kind>]` table that remaps them, kept as its `KEYS` has them by a test (`UPDATE_DOCS=1` writes them).
- Switch's keys remap under `[keys.switch]`, where they went under `[keys.check]`; the built-in editor's under `[keys.editor]`, where they went under `[keys.builtin]`.
- Tiling: the whole tiling as a component, drawn where a tree puts it (beside a sidebar, in a tab), taking keys while focused and the mouse over it, its effects passed to `on_effect`. Example `tiling-beside`.
- Command line: drawn as components, its completions a List and its line typed in a component that holds the cursor; a click on a completion runs it, the wheel scrolls them.
- List: `.unlit(true)` lights no row; a detail under three cells (a key like `w`) shows when it fits whole, where it was dropped.
- The screen's and each pane's status line drawn with the StatusLine component, as they read before; the underline marking where the next pane opens stays.
- StatusLine: one row of segments, as nvim's lualine draws its own, the right giving way first when they don't fit, the left's first always shown; on the bar's ground or the terminal's own. Its own tests, example and docs page.
- The bar drawn as a Navbar: MENU its brand, each workspace a link, the one showing lit, one with errors in the danger colour and one with matches in the info one, the notices, the time and the mode at its right, each whole or not at all.
- A block of the terminal's own colour (a theme's `transparent` bar) writes in the theme's text colour: white was drawn on it, white on white on a light terminal.
- Navbar: `NavLink` for a link in a colour of its own (`.item`), the brand as a link (`.brand_link`), and each link chosen said on `on_event` as `press`. Its own tests and example.
- The map drawn as components: a Drawer rising from the command line as the leader's does, its rows a List with what each node is at the right, a `+` before each marked, the keys on its last line. A click goes to a row, the wheel moves.
- The explorer drawn as components, as a finder: the tree's guides, marks and line numbers in each row, folders in the accent colour, and a file's forms to insert as a list of their own. A click opens a row or picks a form, the wheel moves.
- Settings drawn as components, as a finder: Node and Colours are its tabs, each setting's value at the right of its row, and a label or a colour is typed in its line, a bad colour's reason under it all. A click on a row or a tab goes there.
- Help shows its cursor again: drawn as components, its typed line had no focus, so no cursor.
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
- `Role` has a `Panel`, and `Roles` and the tiling `Theme` a `panel` field: a `match` on `Role` with no `_` arm, or either written out in full, needs it.
- The tiling `Theme` has a `zone` field: a `Theme { .. }` written out in full needs it.

### Changes

- List and StreamTable: an action's form sent after its row went stays open and says it was not sent. It closed without a word, and what was typed was lost.
- DatePicker: `PageUp` and `PageDown` go a year back and on while picking by month. They did nothing there.
- DatePicker: with no `min` or `max` it stays within the years 1 to 9999. A day past them was written `+10000-01-01`, which no form reads back.
- A config line that binds the `app_key` is listed as not used: the app key opens the leader before any mode sees it, and the binding was silently dead.
- Tiling: `bind` and `define` take the host's own commands too, as the command line does; they were refused as no command.
- Tiling: a pane that changed on a workspace not shown no longer keeps the host drawing at its full rate until it is shown again.
- Tiling: `confirm_kill` names what a chain runs when it does something before its kill (`focus left; kill`). It named the pane focused, and `y` closed another. A pane's own command asks once for the whole chain.
- Tiling: the explorer reads the disk on threads of its own. A folder on a slow or hung mount held up every pane.
- Tiling: `keys tmux` alone reads i3's keys under tmux's and starts in COMMAND. It started in INPUT, with COMMAND's letters out of reach.
- Tiling: a reload that takes out `keys i3` goes from COMMAND to INPUT. It stayed in COMMAND, whose plain keys then ran as you typed.
- Tiling: with `keys simple`, Alt+i while typing is the program's, and `hints on` no longer covers a pane's last row.
- Tiling: a pane refused for want of room says what is short: `refused: no room: the panes need 123 columns (terminal: at least 40), there are 120`. It said `refused: no room` alone.
- Tiling: `:timer 1m` counts one minute down. It ran the config's 25 minutes, with `1m` kept as the line to run at the end.
- Tiling: the command line's completions are drawn on their own ground. The pane beneath, its bottom line say, showed between a row's name and its note.
- Tiling: a floating pane's grip shows the pane's corner, on the mode's colour as before.
- Tiling: `Components::create_from` makes a pane knowing the pane it is opened from, so a host can start a shell in that one's folder. It calls `create` by default.
- Tiling: `statusbars line` puts the status line and the command line on one row, and gives the panes the row saved. What you type, or a message, is at the left behind a `>`, the status at the right; short of room the status's segments go one by one, the mode last. A click at the left opens the command line.
- What floats has a ground of its own, the role `panel` (`client.panel`): menus, drawers and popups, and in tiling the Explorer, Help, the menu, the finders, the settings, the map and floating panes, which were on the panes' ground. A background a floating pane's program sets itself stays. `client.panel transparent` puts tiling's back.
- Tiling: `Esc` three times in a row stops a running `:timer`, as its `unlock` key does, and a line under the digits says both. With `unlock none` no key stops it, as before.
- Tiling: a pane's corners are brighter than its lines, halfway to white, as a component's are, and corners and joins stay thin when the focus thickens its sides. A join (`├ ┬ ┼`) has its line's colour.
- Tiling: the menu's name on the bar is `≡`, not `MENU` (`Components::menu_name` gives another), and the default status line no longer says where the pane is in the tree. `statusline mode pane | program position` brings `1>1>3` back.
- StreamTable: a `≡` at the right end of the headings opens its menu, as `m` does. `.menu(false)` leaves it out, and so does a table under 16 cells wide.
- Tiling: `close workspace` by hand asks first, once for all its panes, as `kill` does: `Close workspace 1 and its 3 panes? y/n`. A script or the API is never asked, and `confirm_kill off` turns both questions off.
- FileBrowser: read again (`r`, `zh`) it stays scrolled where it was. The cursor stays on its entry from view to view. In the tree `/` filters the lines and `Enter` opens the match, a double click opens a file, and a folder that can't be read says so. Set-user, set-group and sticky show in the permissions, and `PathJumped` isn't sent for a jump refused.
- FileViewer: a log, a table and Markdown say when the file was cut, a file that fails again calls `on_error` again, and a file is laid out once, not on each draw.
- Terminal: lines scrolled back to stay in place as more come in. A password field keeps nothing to undo or paste back.
- RestSource: a service that gives fewer rows at a time than asked for no longer leaves blank rows, and a row added and answered with nothing is taken as added.
- Kanban: a click on a tab of a narrow board shows its column, where it folded it away. Graph: only nodes added are new when a feed sends all its rows again. Treemap: `/` searches labels and names, and an instrument heard on the channel opens the group it's folded in. Timeline: a long label takes half the width at most. Markdown: the outline scrolls with the text.
- Calendar: all-day events show in the week, in rows over the hours, and the agenda scrolls to the cursor on a day longer than the pane.
- FileViewer: with wrap on, a search marks its matches and `n` and `N` go to them, and `w` keeps the line at the top.
- `Tab` after `Ctrl-w` goes on to the next stop. It did nothing.
- Terminal: a new `program` starts with nothing of the last one's, its exit and its error neither. A paste no longer holds up the app while the program isn't reading, and can't end its own brackets.
- Kanban: the cursor goes with its card when the card moves, and stays in its place when the card goes. `x` could stop another task. A click on an open card's panel does nothing to the cards under it, in Calendar too.
- Calendar: the cursor stays on its event as others come and go, a click sends the clicked day's events, two events in one hour no longer mix their titles, and `<<`, `>>` and the wheel say the day they moved to.
- Heatmap: clicks land on their day with no border. FileBrowser: the columns view in a tall pane is one column, a double click on a folder opens nothing inside it, and one started at `.` goes up.
- FileViewer: another file starts at its top with no search. A `"` inside a CSV field no longer runs rows together.
- Graph: the cursor's node stays in view through a zoom or a resize. EdgeChart: the wheel scrolls the cursor's column.
- `Live`: a chart drawn again has the bars sent before and goes on getting them, and several charts can share one.
- `RestSource`: a change answered with a redirect is an error that says where the rows moved. Followed, a 301 or 302 turned it into a read, and the table said it was saved. A change saved with an empty answer reads the row again.
- Tiling: a link clicked or a copy made with the mouse in the focused pane happens at once, not at the next key. `Component::asked` is new; a pane that wraps a `ComponentPane` hands it on.
- Tiling: a workspace with a wide character in its name is clicked on the bar, a pane's menu closes when its pane ends, and a mode left by its timeout after `mode --once` stays when entered again.
- The i3 source gives up an i3 that never answers, and does without the `output` event where it isn't known.
- `Windows` and `Workspaces` call `on_submit` and `on_select` only when the command was sent.
- Tiling: in COMMAND the bar says COMMAND while it binds any of `h j k l`, though the focused pane's tree is choosing rows: the word names who gets the keys.
- Terminal: `h j k l` and the arrows typed to the program no longer move the focus out of the terminal.
- Ladder: a click orders only with the left button and only inside the border; `b`, `s` and `x` do nothing once the cursor's price has gone, where they took the price next to it; a count works with `j`, `k`, `+` and `-`; `.` doesn't cancel again.
- OrderTicket: `h` on Buy leaves the ticket, where it turned the order into a sell; `Right` goes from Buy to Sell; only the left button clicks; `j` and `k` leave at the last field and the first.
- DataTable: undo and redo write the field they changed after a column is dragged, and an edit is saved to its own row after the rows move. A delete keeps the row it deleted for undo, wherever the cursor went. A new source starts with nothing to undo. `r` fetches the rows again at once, and rows that change faster than the source answers still show.
- `LiveSource`: one read from a busy feed stops once no one shows it.
- Kernel: `Ctrl-w` and a direction works from inside a component that takes the letter. `j` and `k` go on through rows scrolled out of view, where they jumped past them. `Ctrl-o` in a modal keeps the places behind it. A very long count no longer stops a debug build.
- Runtime: quitting right after a script is run no longer leaves it running.
- Select, DatePicker, Kanban and Calendar: a move at the end of an open list, or with a card open, stays in it. Menu, Treemap and FileBrowser let the focus go at their edge; Treemap takes the arrows, and `Right` opens a folder in FileBrowser's tree. Kanban: `.` doesn't stop another task. DatePicker drops a half-typed time on any other key.
- `EdgeChart`: a double click submits the edge, as `Enter` does.
- List, LogView, Tree, Inspector, Diff, Markdown, FileViewer and FileBrowser take `Ctrl-f` and `Ctrl-b` for a page. List, LogView, Tree, Inspector and Diff take `z z`, `z t` and `z b` to scroll the cursor's row, and List and LogView `y y` to copy it. Visual mode in a List and a LogView shows the rows chosen, says `KeyMode::Visual`, and copies them with `y`.
- StreamTable: `l` and `Right` open the row under the cursor and `h` and `Left` fold it in any column of a nested table, not only the first.
- List with its rows from the bottom up: `Ctrl-d` and `Ctrl-u` go the way they say, and `j`, `k` and the arrows are themselves in the search, the menu, the actions and an open level, where `k` typed a `j`.
- LogView: `Ctrl-b`, `H`, `M`, `n` and `N` stop following, so the next line doesn't take the cursor back to the end, and the `g` of `g t` no longer does.
- Diff: `z`, `]` or `[` before `h`, `j`, `k` or `l` no longer moves the focus out of it.
- Tiling: the mode on the bar, the pane's corner and the status line follows the tree in the focused pane: `VISUAL` while its table chooses rows, `INPUT` while a field in it takes text. It's shown only, so the same keys go to the same places. `Component::shown_mode` says it for a pane of your own, and `ComponentPane::key_mode` reads it.
- StreamTable takes the keys every component is getting: `z z`, `z t` and `z b` scroll the cursor's row to the middle, the top and the bottom, `y y` copies it as `Ctrl-c` does, and `*` shows only the rows with the same value as the cell under the cursor. `z` and `y` are now taken in every StreamTable, and wait for a second key. A count typed before a `z` no longer goes to the next move.
- Runtime: an app that quits, or a config that drops a unit, just as that unit's program starts now waits for it to end, and `stop_all` waits longer for one that ignores TERM. Either could leave it running.
- DataTable: a table over a live source that showed no rows never showed the first ones to come, and one shown just as its rows came could miss them until the next change. Both follow the source now.
- Kernel: `Sender::work` counts a component's own thread as work under way until what it gives is dropped, so `Kernel::is_idle` waits for it as it does for a task. DataTable's pages count.
- DataTable takes the keys every component is getting: `z z`, `z t` and `z b` scroll the cursor's row to the middle, top or bottom, `y y` copies the row, `r` fetches the rows again and `*` shows only the rows like the cell. When editable, `d d` deletes, `u` and `Ctrl-r` undo and redo, `O` adds and `a` edits. The old keys still work.
- `HandOver`: a component asks for a program on the terminal, such as an editor, with `run(command, done)`. The app parks its key reader, leaves the screen to it, waits for it to end, takes the screen back and draws it afresh, then calls `done` with how it went.
- `DataTable::on_cursor`: told the key of the row the cursor comes to, the first included.
- `DataTable::on_position` and `StreamTable::on_position`: told the cursor's row, from 1, and how many rows there are, as either changes.
- `StreamTable::nest_by` and `nest_count`: rows nest under the row their field names, folding with `Right` and `Left` on the first column, and a column shows how many are under each as a bar.
- DataTable and StreamTable move as vim does: a count before a move (`5j`), `g g` and `G` to row n, `Ctrl-d`, `Ctrl-u`, `Ctrl-f`, `Ctrl-b` for half and whole pages, `H`, `M`, `L` to the top, middle and bottom in view, `w`, `b` a column on or back, `0` or `^` and `$` to the first and last columns.
- `Drawer::seam(true)`: a drawer without its outline still gets a line where it meets the content.
- `DataTable::bar(false)` hides its status line, as StreamTable's can, but for a search or filter being typed.
- `Drawer::outline(false)`: no outline and no space inside it, what's in it filling the panel to its edge.
- StreamTable sends `edge`, state `left`, for Left on its first column.
- StreamTable: a `TableControl` drives it from code (sort, hide a column, open the menu on a tab, go to a context, put a view back, list the programs feeding it on the Sources tab). The menu has an Alerts tab: the source's alerts newest first, Enter going to an alert's row. Picks and actions carry the row's `cells`, and actions their `name` and `intent`.
- DataTable: a failed page no longer writes its error on every row; the reason goes on the status line once, or to the new `on_error`.
- Tables: drag a heading onto another to move its column. DataTable says its columns' order and sort with `on_layout` and takes them back with `.layout(..)` (`TableLayout`, serde), so an app can keep them; a StreamTable says them with its `columns` and `sort` events and takes them back with a `TableControl`'s `view` command.
- Apps run with `App::builder().run()` show the terminal's cursor where text is typed (a footer line, an input), as tiled apps already did.
- List and StreamTable: a context heard before any rows came waits for them instead of being dropped, and the cursor it puts on a row is told to `on_select` even when that is the first row it's on.
- ComponentPane: `draw_unseen(width, height)` lays out a pane no host has drawn yet, so keys and commands sent to it with no one watching (a session with no client) reach its components.

- `App::builder().keymap(..)`: an app's own remaps of components' keys, under its config's (`Keymap::with` puts one keymap over another), kept on `:reload`.
- `.autofocus(true)` asks once the component has room, and in a Drawer once it has slid in, so a form opened in a drawer has its first field focused. It asked as it first rendered, before it had room, and the request went to the next focusable that had, or nowhere.
- Drawer: slid away, it gives the focus back to what's under it, and opened again it no longer slides straight away for the focus leaving it.
- `feed_channel()`: changes pushed from code on any thread, a `FeedSender` and the `FeedStream` a `Feed::stream` or `Ladder::stream` reads.
- Candles: `g`/`Home` to the oldest candle, `G`/`End`/`Esc` back to following the newest, and `Enter` picks the candle under the cursor (`on_submit`, `submit` on `on_event`).
- `ComponentPane::take_unheard`: the keys no component in the pane took, for the host to hand on.
- A tiling config remaps components' keys as an app's `[keys.<kind>]` does: `map list J Down next` for every List, `map id:hosts n next` for one by id. A key reads as the config writes it (`Ctrl+d`) or as a component names it (`Ctrl-d`). They go over the keymap the host gives `Manager::set_keymap`, and a reload takes them.
- DataTable: live rows. A `DataSource` can say its rows changed by themselves (`watch`, with `Watch` and `Watchers` for a source of your own), and the table fetches its pages again, at most once a frame, the old rows shown undimmed until the new are in. `MemorySource` says so, so two tables over one see each other's edits, and keeps the last eight orders asked for, one per table. `LiveSource` holds rows fed as a List's are (`schema`, `rows`, `upsert`, `remove`); `LiveSource::of(&runtime, name)` shares one per runtime source, read once on its own thread however many show it, and stops five seconds (`.grace`) after the last goes. Example `data_table-live`.
- Autocomplete: a `×` clears it (`.clearable(false)` to leave it out), `Left` from the start of the text goes to the chips to move along and `Delete` them, and below `Sm` the list goes across the screen as a Select's does. Its keys gained `left`, `right` and `remove`.
- vt100 is used without its `std` feature, so a terminal's title (or any OSC string) never ended is held to 1024 bytes instead of growing without end. An app depending on vt100 with `std` itself still gets it.
- FDC3: `Agent::set_starting_channels` starts over with a config's channels when it's read again: taken at once unless the user channels are the host's own, else what a reset goes back to.
- FDC3: `findIntent` without a context finds every app that handles the intent. It left out those that take only some context types, so an app was told nobody had an intent it could then raise.
- FDC3: a handler can say why it has no result, `Client::reject`, the `error` field of `intentResultRequest` (an i3tui addition) or `error` in `fdc3.result`; the raiser hears it as its `raiseIntentResultResponse`'s error. `IntentResultRequest` has a new field, `error`.
- Transitions, after MUI's: `Fade`, `Slide` (from any edge), `Collapse` (what's below moves down as it grows) and `Grow`, 150 ms in or out, none with reduced motion. `Canvas::recolour` lets a leaf change the colours of what's drawn under it.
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
