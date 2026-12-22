# Autocomplete

A text field with a list of options under it that narrows as you type, as MUI's Autocomplete. Pick one with the arrows and `Enter`, take several as chips, or take whatever is typed. The options can be given, or asked for as you type, from code or from a source of the runtime.

## Example

```text
Food
┌──────────────────────────────────────┐
│ pe▏                                ▾ │
└──────────────────────────────────────┘
▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔
▏ Fruit                                ▕
▏ pear                                 ▕
▏ apple                                ▕
▏ Vegetables                           ▕
▏ pepper                               ▕
▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁
```

```rust
# use i3tui::components::{Autocomplete, Suggestion};
# use i3tui::kernel::{Cx, Element};
# fn food(cx: &mut Cx, _: &()) -> Element {
let food = cx.use_state(String::new);

Autocomplete::new([
    Suggestion::new("apple").group("Fruit"),
    Suggestion::new("pear").group("Fruit"),
    Suggestion::new("leek").group("Vegetables"),
    Suggestion::new("pepper").group("Vegetables"),
])
.label("Food")
.value(food.get())
.on_change(move |v| food.set(v))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-autocomplete.svg)

## Picking

The list opens as you type, or with `Down` or a click. What you type finds options the way a [Select](select.md)'s search does: the letters in order but not together, so `pe` finds `pepper` and `apple`, the best match first, the matched letters lit. `.matcher(Matcher::Prefix)` or `Contains` match otherwise.

The arrows move through the list and `Enter` or a click picks. The field then shows the option, and the list closes. `Esc` closes the list and keeps what was there.

The value is always one of the options: text that matches none says `No options`, and `Enter`, `Tab` or a click away put the value back in the field. Emptying the field and leaving it clears the value.

## Free text

With `.free_solo(true)` the options are only suggestions, and whatever is typed can be the value: `Enter` takes it when the arrows aren't on an option, and so does `Tab` or a click away. With nothing matching, the list stays shut.

```text
Command
┌──────────────────────────────────────┐
│ git x▏                             ▾ │
└──────────────────────────────────────┘
would run: git x
```

## Several

With `.multiple(true)` each pick is a chip in the field, drawn as a [Tag input](tag-input.md)'s chips are. The list stays open, each option with a tick, and picking a ticked one takes it away. `Backspace` with nothing typed removes the last chip, and a click on a chip removes it. `Left` at the start of the text goes to the chips: `Left` and `Right` move along them, `Delete` or `Backspace` removes the one it's on, and `Esc`, or `Right` past the last, goes back to the text. With `.free_solo(true)` too, `Enter` makes a chip of what's typed.

```text
Regions
┌──────────────────────────────────────┐
│  us-east-1   eu-west-1  ▏            │
└──────────────────────────────────────┘
▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔
▏ [x] eu-west-1                        ▕
▏ [ ] eu-central-1                     ▕
▏ [x] us-east-1                        ▕
▏ [ ] us-east-2                        ▕
▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁
```

## Options as you type

The options can come from somewhere slow, asked for with each query. The list says `Loading…` until the answer for the last query comes; one for a query typed over since is dropped. The options that come aren't filtered again, only lit where they match.

From code, `.load(f)` calls `f` with the query and a `Reply`. It's called on the drawing thread, so send the `Reply` to another thread and answer from there:

```rust
# use i3tui::components::{Autocomplete, Suggestion};
# fn lookup(q: &str) -> Vec<Suggestion> { Vec::new() }
Autocomplete::new(Vec::<String>::new())
    .label("City")
    .load(|query, reply| {
        let query = query.to_owned();
        std::thread::spawn(move || reply.send(lookup(&query)));
    });
```

From a source of the runtime, `.source(name)` sends it `{"query": "se"}` and takes back `{"query": "se", "options": [...]}`, each option a string or `{"label": "Seoul", "group": "Asia", "count": 9410, "note": "..."}`. A source's answer is cut to its first 1000 options. The field has the source's badge.

```text
City
┌──────────────────────────────────────┐
│ se▏                                ▾ │
└──────────────────────────────────────┘
▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔▔
▏ Loading…                             ▕
▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁
```

`.loading(true)` says `Loading…` in place of the options too, for options the app gets itself.

## Groups

An option made with `Suggestion::new(name).group(heading)` is listed under its heading, the options of one group together and the groups in the order they first come. The arrows and clicks pass over the headings. `.count(n)` puts a number at the right of an option, and `.describe(note)` a muted note beside it from `Lg`.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Autocomplete::new(options)` | `impl IntoIterator<Item = impl Into<Suggestion>>` |  | the options; strings will do |
| `.value(v)` | `impl Into<String>` | none | the chosen option, or the text taken; empty for none |
| `.values(vs)` | `impl IntoIterator<Item = impl Into<String>>` | none | the chips, when it's multiple |
| `.multiple(b)` | `bool` | `false` | several, each a chip |
| `.free_solo(b)` | `bool` | `false` | whatever is typed can be the value |
| `.clearable(b)` | `bool` | `true` | a `×` at the right while there's a value or text; a click on it clears both |
| `.matcher(m)` | `Matcher` | `Fuzzy` | `Fuzzy`, `Prefix` or `Contains` |
| `.load(f)` | `Fn(&str, Reply)` | none | asks code for the options of each query |
| `.source(name)` | `impl Into<String>` | none | asks the runtime's source for them |
| `.loading(b)` | `bool` | `false` | `Loading…` in place of the options |
| `.label(s)` | `impl Into<String>` | none | above the field |
| `.placeholder(s)` | `impl Into<String>` | none | shown while nothing is typed or chosen |
| `.width(n)` | `u16` | its column, 40 from `Md` | the field this many cells wide |
| `Autocomplete::bind(field, options)` | `Field<String>` |  | one field of a form's value ([Form](form.md)) |

Plus the [common options](../kernel/composition.md#common-options).

A host sets its value by id (see [the contract](../extend/contract.md#values)): an option's text, or the chips as a list or one line with commas when it's multiple.

## Responsive

The list opens under the field, as wide as it, or over it when there's no room below, the best match then next to the field. Below `Sm` it goes across the screen instead, as a Select's does, the label and what's typed over it. The field is as wide as its column, and stops at 40 columns from `Md` outside a Form. Notes beside the options show from `Lg`.

## Keys

| keys | does |
|---|---|
| type | filter the options, opening the list |
| `Down`, `Ctrl+n` | open the list, or the option below |
| `Up`, `Ctrl+p` | the option above; free solo, from the first back to what's typed |
| `Enter` | pick the option, or take what's typed |
| `Backspace` | a letter back; with none, the last chip, when it's multiple |
| `Left` | at the start of the text, to the chips; on them, the chip before |
| `Right` | on the chips, the chip after, or back to the text past the last |
| `Delete` | on the chips, remove the one it's on |
| `Esc` | close the list, nothing changed; on the chips, back to the text |
| `Tab` | take what's typed, and go on |

<!-- actions: Autocomplete -->
`Autocomplete`'s actions, remapped in `[keys.autocomplete]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `pick` | `Enter` | pick the option, or take what's typed |
| `next` | `Down`, `Ctrl-n` | open the list, or the option below |
| `prev` | `Up`, `Ctrl-p` | the option above |
| `remove-last` | `Backspace` | remove the last chip, nothing typed |
| `left` | `Left` | to the chips from the start of the text, or the chip before |
| `right` | `Right` | the chip after, on the chips |
| `remove` | `Delete` | remove the chip, on the chips |
| `close` | `Esc` | close the list, or back from the chips |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `String` | the value changed; empty when cleared |
| `on_choose` | `Vec<String>` | a chip came or went, when it's multiple; every chip in order |
| `on_select` | `String` | the arrows moved onto an option |

Each also goes to `on_event`, as `change`, `choose` and `select`.

## Accessibility

No meaning rests on colour alone: the option the arrows are on is bold on its own ground, reversed with `NO_COLOR`, the matched letters are bold as well as lit, a group's heading is bold, and a pick when it's multiple has a `[x]`. With `NO_COLOR` the chips are bracketed.
