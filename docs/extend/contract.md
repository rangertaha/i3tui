# The component contract

Every component is used the same way: the same builder, the same names for
the same options, the same events for the same happenings. Knowing one
component, you know how to use them all, and a component can be written,
tested and changed on its own, against this page, without reading the
others. `tests/source_rules.rs` in `i3tui-components` checks the parts of
it a test can see.

## The builder

A component is a builder: `Name::new(..)` takes what it can't do without,
each option is a method taking `self` and giving it back, and it becomes an
[`Element`](../kernel/index.md) with `.into()`, so it nests in any other.

```rust
# use i3tui::components::Card;
# use i3tui::theme::Variant;
let card = Card::new().title("Disk").variant(Variant::Warning);
```

A component made of other components builds them the same way: the
contract holds all the way down.

## Options every component has

These come from one place (`common_options!`), so they can't drift, and
every component has them:

| Option | Means |
|---|---|
| `.key(k)` | keeps its state when its siblings move, as a React key does |
| `.hidden(bool)` | not drawn and takes no room, its state kept |
| `.id(id)` | its name: what its events say they come from, and its section, `[components.<id>]`, in the app config |
| `.autofocus(bool)` | takes the focus as it first shows, so its keys work without Tab first |
| `.disabled(bool)` | drawn dimmed, takes no keys or clicks; Tab passes it |
| `.on_event(f)` | every event it has, as one [`ComponentEvent`](#one-stream-of-events) |
| `.events_to(w)` | the same, written to `w` as lines of JSON |

Every component has an id: the one given, or else its path in the tree,
`Card/List#hosts`. A path is made of each container's name, its key when
it has one (`#hosts`), or its place among unkeyed siblings of its name
(`[2]`), so it names one component, and a keyed one keeps it as it moves.

An option one of these names, wherever a component offers it, means this
and takes this:

| Option | Takes | Means |
|---|---|---|
| `.variant(v)` | `Variant` | its colour: Primary, Success, Danger, … |
| `.border(b)` | `Border` | its outline |
| `.title(t)` | `impl Into<String>` | the words on its top border |

## Events

An event is an `on_` method taking a closure. Its name says what
happened; what the closure gets is the component's own value (an index,
a string, a row's key, a date).

| Event | When | Gets |
|---|---|---|
| `on_press` | it's pressed: Enter, Space or a click | nothing |
| `on_change` | its value changed | the new value |
| `on_select` | its cursor moved onto an item | the item |
| `on_submit` | an item or value is confirmed: Enter, a double click | it |
| `on_choose` | several are chosen at once | them all |
| `on_open` | it opened or showed | what opened, if anything |
| `on_close` | it closed, was dismissed or hidden | why, if it says |
| `on_cancel` | the user gave up (Esc in a form, a stepper) | nothing |
| `on_error` | something it did failed | what went wrong |
| `on_copy` | it put something on the clipboard | the text |
| `on_layout` | its columns were moved or its sort changed, by the person | how they are now, to give back later |
| `on_cursor` | a list's cursor came to a row, the first included | the row's key |
| `on_position` | a list's cursor row or its number of rows changed | the row, from 1, and the total |
| `on_key` | a key it doesn't use itself | the key |
| `on_event` | anything above, as one stream, for scripts and logs | the event |

Nothing else starts with `on_`: a setting is named for what it sets
(`overflow`, not `on_overflow`).

### One stream of events

Each event a component has also goes to `.on_event` and `.events_to` as a
`ComponentEvent`: its id, the event's name without `on_` (`press`,
`change`, `select`, …) and its value as JSON. Scripts, logs and hosts
such as imux take every component's events this one way, without knowing
its types:

```json
{"id": "pick", "event": "change", "value": 1}
```

## Values

A component with a value that changes (an input's text, the chosen
button, a page number) takes it from outside too: `.value(v)`, or
`.selected(i)` when it's a place in a list. Set it again and it shows the
new one; `on_change` says when the user changed it. So an app can set,
restore and keep in step any component's value, and a component's own
state never hides it.

A component with an `.id(..)` can also be set from outside, by id, through
a [`Remote`](../components/index.md) provided above it: its value (an input's or
text area's text, a range's number, a check's or switch's state, the
choice of a radio, select, tabs, button group or list), the focus, or hiding
it. The component shows whichever changed last, its own `.value(..)` or the
host's. A linked app's
host does this with its `set` messages.

## Focus and keys

A component that takes keys is focusable, lets Tab out of it, and names
what it does from the keyboard: each action, its keys and what it does.

```rust
# use i3tui::components::Button;
# use i3tui::kernel::KeyAction;
assert!(Button::KEYS.contains(&KeyAction::new("press", &["Enter", "Space"], "press it")));
```

`Name::KEYS` is the table, given to its `Component` as `const KEYS`. The
kernel knows it from there, so it can:

- list the focused component's keys in `?` and the leader's panel
  (`Kernel::focused_keys`);
- remap them. A `Keymap` gives an action other keys for every
  component of a kind or for one by its id, and an app reads it from the
  config's [`[keys]`](../customize/app-config.md#keys). The kernel
  translates a remapped key into the action's own before the component's
  handlers hear it. A key the remap took from the action does nothing
  there and goes on to what's around;
- tell an action, which `.` does again, from a move. It goes by the key,
  unless the action says `.acts()`, `.moves()` or `.once()`
  ([The last action again](../kernel/keys.md#the-last-action-again)).

## Theming

A component takes its colours from the theme around it, never its own: in
`i3tui-components` through `Skin::of(cx)`, elsewhere through
[`use_theme`](../customize/theme.md). A `Variant` picks among the theme's
colours, not a colour of its own.

## Its own files

Each component has, beside its source (`src/NAME.rs`):

- its tests, `tests/NAME.rs`, which use it as it's built, the components
  it's made of included, and call `contract!("NAME", …)`: that checks its
  source keeps this page, and that hidden it draws nothing, disabled it
  takes nothing, and `autofocus` gives it the focus;
- a folder of examples, `examples/NAME/`, each running it alone, with the
  Makefile every folder has (`make` lists them, `make NAME` runs one,
  `make test` and `make check` test it);
- its page, `docs/components/NAME.md`.

`make component C=NAME` lints, tests and checks the pictures of that one
component in seconds. A fix inside a component it's made of is tested
with that one's tests and those of the components that use it.
