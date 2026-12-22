# Tag input

An input that turns each thing you type into a chip, as you press a separator or `Enter`. It completes from a list, takes the last chip back into the field with `Backspace`, and keeps to the limits and rules you set.

## Example

![Tag input drawn in the i3tui theme](../img/components/tag-input.svg)

```text
Labels                                                                  
┌────────────────────────────────────────────┐                          
│  bug   ui   docs  ne▏                      │                          
└────────────────────────────────────────────┘                          
    new                       41                                        
    needs-review              12                                        
    network                    3                                        
 3 of 5  Enter or , adds  Backspace takes one back                      
                                                                        
```

```rust
# use i3tui::components::TagInput;
# use i3tui::kernel::{Cx, Element};
# struct Repo;
# impl Repo {
#     fn labels_matching(&self, typed: &str) -> Vec<&'static str> {
#         ["new", "needs-review", "network"].into_iter().filter(|l| l.starts_with(typed)).collect()
#     }
# }
# #[allow(non_upper_case_globals)]
# static repo: Repo = Repo;
# fn labels_field(cx: &mut Cx, _: &()) -> Element {
let labels = cx.use_state(Vec::<String>::new);

TagInput::new(labels.get())
    .label("Labels")
    .complete(|typed| repo.labels_matching(typed))   // impl IntoIterator<Item = Suggestion>
    .max(5)
    .on_change(move |l| labels.set(l))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-tag-input.svg)

## Parts

- **The field**: a box like [Input](input.md)'s, with your chips first and the text you're typing after them. It wraps to more rows when the chips don't fit on one.
- **Chips**: one colour each, a block of Tron cyan with dark text and the tag's name. The chip you're on, when you've stepped onto one, is white with an `x` after its name.
- **Completion**: a Tron panel under the field with what matches what you typed. Matched letters are bold orange, the row you're on glows, and the count at the right is how often it's used.
- **The help line**: how many you have and how many you can, `3 of 5`, and the keys that matter. It's muted.
- **No border**: with `.border(Border::None)` the field's name goes to its parent's top line or its bar, and focus shows by the glow on the chip you're on, or the thin `▏` bar. See [Borders on or off](../customize/look.md#borders-on-or-off).

:::{admonition} Not built yet
:class: planned
`.border(Border::None)` isn't built yet: the field always has its box.
:::


## Adding

A chip is made when you press a separator or `Enter`. The separators are `,` by default, and `.separators([',', ';', ' '])` sets them: a space suits tags, a `;` suits email addresses. Pasting a line with separators in it makes one chip for each piece. The text is trimmed, and an empty piece makes no chip.

With completion, `Down` and `Up` move through the matches, `Tab` takes the match you're on into the field and `Enter` adds it as a chip. With no match chosen `Enter` adds what you typed as it is.

A tag that's already there isn't added twice: the chip that has it flashes once and the help line says `NOTE  "ui" is already there`.

:::{admonition} Not built yet
:class: planned
The chip doesn't flash yet. The help line says it.
:::


## Taking back and removing

`Backspace` in an empty field takes the last chip back into the field as text, so you can fix a typo without retyping it. `Left` from the start of the field steps onto the last chip (`Shift+Tab` leaves the field, as `Tab` does the other way), and from there `h` and `l` (or the arrows) move between chips. `x` or `Delete` removes the chip you're on, and `Enter` takes it into the field. A click on a chip removes it too, and the chip shows its `x` while the pointer is over it.

:::{admonition} Not built yet
:class: planned
The `x` while the pointer is over a chip isn't built yet: it shows on the chip you've stepped onto.
:::


![tag input chips](../img/components/tag-input-chips.svg)

<!-- svg: tag-input-chips -->
```text
Labels                                                                  
┌────────────────────────────────────────────┐                          
│  bug x   ui   docs                         │                          
└────────────────────────────────────────────┘                          
 h l pick a chip  x removes it                                          
                                                                        
Recipients                                                              
┌────────────────────────────────────────────┐                          
│  ada@example.com   bob@  ▏                 │                          
└────────────────────────────────────────────┘                          
 ERROR "bob@" is not an email address                                   
```

Above, the first chip has been stepped onto: it's white and shows its `x`. Below, a rule rejected a chip. It's a red block, and the line under the field starts with `ERROR` and says why, so it reads without colour.

## Limits and rules

`.max(n)` stops chips at `n`. When you're at the limit the help line says `FULL`, and the field keeps your text but adds nothing until you remove a chip.

![tag input full](../img/components/tag-input-full.svg)

<!-- svg: tag-input-full -->
```text
Labels                                                                  
┌──────────────────────────┐                                            
│  bug   ui   docs   api   │                                            
│  perf  ▏                 │                                            
└──────────────────────────┘                                            
 5 of 5 FULL                                                            
 Remove one to add another.                                             
                                                                        
```

`.min(n)` asks for at least `n`, and a form's validation says so if there are fewer. `.each(f)` checks each tag when it's made: a rule like an email check, a length or a pattern. A tag that fails is kept as a red chip, with its error under the field, so you can see and fix it; the form refuses to submit while any chip is red. `.unique(false)` allows repeats.

## Variants

The list can be open or closed. An open list suggests, but you can add anything. A closed list, `.only_from_list(true)`, adds only what's in the list. If nothing matches, the panel says `NO MATCH` and `Enter` adds nothing.

![tag input closed](../img/components/tag-input-closed.svg)

<!-- svg: tag-input-closed -->
```text
Team                                                                    
┌────────────────────────────────────────────┐                          
│  ada   bob  xyz▏                           │                          
└────────────────────────────────────────────┘                          
    NO MATCH                                                            
    Only names from the list are added.                                 
                                                                        
                                                                        
```

The list can be a fixed set, or a source that answers as you type, `.complete_from(source)`, for a list too big to hold. A source's answers stream into the panel as they arrive, and a newer keystroke drops the answer to an older one.

:::{admonition} Not built yet
:class: planned
`.complete_from(source)` isn't built yet. `.complete(f)` is asked again on every keystroke.
:::


## Options

| builder method | type | default | does |
|---|---|---|---|
| `TagInput::new(tags)` | `impl IntoIterator<Item = String>` |  | the chips |
| `.label(s)` / `.help(s)` | `impl Into<String>` | none | above, below |
| `.complete(f)` | `Fn(&str) -> impl IntoIterator<Item = Suggestion>` | none | what matches what you typed |
| `.complete_from(s)` | `Source` | none | matches from a live source |
| `.only_from_list(b)` | `bool` | `false` | only list entries become chips |
| `.separators(s)` | `&[char]` | `[',']` | the keys that end a chip, besides `Enter` |
| `.min(n)` / `.max(n)` | `usize` | none | how few and how many |
| `.each(f)` | `Fn(&str) -> Result` | none | a check for each tag |
| `.unique(b)` | `bool` | `true` | refuse repeats |
| `.case_sensitive(b)` | `bool` | `false` | whether `UI` and `ui` are one tag |
| `.removable(b)` | `bool` | `true` | chips show an `x` and can be removed |
| `.placeholder(s)` | `impl Into<String>` | none | shown while there are no chips and no text |
| `.on_change(f)` | `Fn(Vec<String>)` | none | after any add or remove |
| `.expose(name)` | `&str` | none | lets programs outside the app read and set the tags through the control socket |
| `.draggable(b)` | `bool` | `false` | not its own; in a Modal or another floating container, it's the floating container around it that moves |
| `TagInput::bind(field)` | `Field<Vec<String>>` |  | one field of a form's value ([Form](form.md)) |

:::{admonition} Not built yet
:class: planned
`.complete_from(s)`, `.expose(name)` and `.draggable(b)` aren't built yet.
:::


Plus the [common options](../kernel/composition.md#common-options).

## Responsive

The field is as wide as its container. Chips wrap to more rows, and the panel takes the field's width at `Xs`. Wider panes give the panel more columns to say more in.

`Xs`, 36 columns: chips wrap onto a second row, and the panel is as wide as the field with names and counts.

![tag input xs](../img/components/tag-input-xs.svg)

<!-- svg: tag-input-xs -->
```text
Labels                              
┌──────────────────────────────────┐
│  bug   ui   docs   api   perf    │
│ ne▏                              │
└──────────────────────────────────┘
  new                           41  
  needs-review                  12  
  network                        3  
 5 of 8                             
                                    
```

`Sm`, 60 columns: everything on one row, a panel of 36 columns with names and counts.

![tag input sm](../img/components/tag-input-sm.svg)

<!-- svg: tag-input-sm -->
```text
Labels                                                      
┌──────────────────────────────────────────────────────────┐
│  bug   ui   docs   api   perf  ne▏                       │
└──────────────────────────────────────────────────────────┘
    new                           41                        
    needs-review                  12                        
    network                        3                        
 5 of 8  Enter or , adds                                    
                                                            
                                                            
```

`Md`, 100 columns: the same, and the help line shows its keys.

![tag input md](../img/components/tag-input-md.svg)

<!-- svg: tag-input-md -->
```text
Labels                                                                                              
┌──────────────────────────────────────────────────────────────────────────────────────────────────┐
│  bug   ui   docs   api   perf  ne▏                                                               │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
    new                               41                                                            
    needs-review                      12                                                            
    network                            3                                                            
 5 of 8  Enter or , adds  Backspace takes one back                                                  
                                                                                                    
                                                                                                    
```

`Lg`, 140 columns: the panel is wider and each match has a description at the right of its name, and the help line adds `Tab completes`.

![tag input lg](../img/components/tag-input-lg.svg)

<!-- svg: tag-input-lg -->
```text
Labels                                                                                                                                      
┌──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│  bug   ui   docs   api   perf  ne▏                                                                                                       │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
    new                   issues that are new                   41                                                                          
    needs-review          waiting on a reviewer                 12                                                                          
    network               connection problems                    3                                                                          
 5 of 8  Enter or , adds  Backspace takes one back  Tab completes                                                                           
                                                                                                                                            
                                                                                                                                            
```

### Tall and narrow

At 36 columns and about 24 rows, the field grows to as many rows as the chips need, and the panel lists six matches instead of three. What's under the field moves down to make room.

![tag input tall xs](../img/components/tag-input-tall-xs.svg)

<!-- svg: tag-input-tall-xs -->
```text
Labels                              
┌──────────────────────────────────┐
│  bug   ui   docs   api   perf    │
│  needs-review   ux               │
│  release   blocked               │
│ ne▏                              │
└──────────────────────────────────┘
  new                           41  
  needs-review                  12  
  network                        3  
  next                           9  
  nightly                        5  
  note                           2  
                                    
 9 of 12                            
                                    
Assignee                            
┌──────────────────────────────────┐
│ ada ▾                            │
└──────────────────────────────────┘
                                    
  Cancel   Save                     
                                    
                                    
```

## With other components

In a [Form](form.md) the tag input lines up with the other fields, and its panel opens over the fields under it. The form's validation reads its `min` and `each` rules. In a Modal or a [Card](../components/card.md) it's the same.

![tag input with form md](../img/components/tag-input-with-form-md.svg)

<!-- svg: tag-input-with-form-md -->
```text
┌─ new issue ──────────────────────────────────────────────────────────────────────────────────────┐
│  Title                                                        Assignee                           │
│ ┌─────────────────────────────────────────────────────────┐  ┌────────────────────────────────┐  │
│ │ Cursor jumps on scroll                                  │  │ ada ▾                          │  │
│ └─────────────────────────────────────────────────────────┘  └────────────────────────────────┘  │
│  Labels                                                                                          │
│ ┌─────────────────────────────────────────────────────────┐                                      │
│ │  bug   ui  ne▏                                          │                                      │
│ └─────────────────────────────────────────────────────────┘                                      │
│     new                           41                                                             │
│     needs-review                  12                                                             │
│     network                        3                                                             │
│   2 of 5                                                                                         │
│                                                                                                  │
│                                                                                                  │
│  Cancel   Create                                                              Ctrl+s creates     │
│                                                                                                  │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

As a filter over a [Table](../components/table.md), each chip is a condition and the rows narrow as you add them. At `Sm` the table drops its columns as it does on its own page, and the bar says how many rows the chips leave.

![tag input with table sm](../img/components/tag-input-with-table-sm.svg)

<!-- svg: tag-input-with-table-sm -->
```text
┌─ issues ─────────────────────────────────────────────────┐
│ ┌──────────────────────────────────────────────────────┐ │
│ │  status:open   label:ui      x filters               │ │
│ └──────────────────────────────────────────────────────┘ │
│ ID    TITLE                        LABELS                │
│ 101   Cursor jumps on scroll       ui                    │
│ 107   Colours wrong in light theme ui                    │
│ 112   Resize flickers              ui                    │
│                                                          │
│                                                          │
│                                                          │
│ Issues  3/12  Filtered by 2                              │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `Enter` | add a chip from what you typed, or from the match you're on |
| `,` and your other separators | add a chip |
| `Down`, `Up` | through the matches |
| `Tab` | take the match into the field |
| `Backspace` | in an empty field, take the last chip back into the field |
| `Left`, `Shift+Tab` | from the start of the field, onto the last chip |
| `h`, `l` | on a chip, the chip before and after |
| `x`, `Delete` | on a chip, remove it |
| `Enter` | on a chip, take it into the field |
| `Esc` | close the matches; on a chip, back to the field |

While you type in the field, `/` and `:` and every letter are characters. On a chip, `/` isn't used and `:` opens the command line with `tags clear`, `tags add NAME` and `tags remove NAME` first.

:::{admonition} Not built yet
:class: planned
The `tags` commands on `:` aren't built yet.
:::

<!-- actions: TagInput -->
`TagInput`'s actions, remapped in `[keys.taginput]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `add` | `Enter` | add the tag typed, or the suggestion |
| `suggestion-next` | `Down` | the suggestion below |
| `suggestion-prev` | `Up` | the suggestion above |
| `left` | `Left`, `h` | to the tags, or the tag before |
| `right` | `Right`, `l` | the tag after, on the tags |
| `remove` | `Delete`, `x` | remove the tag, on the tags |
| `remove-last` | `Backspace` | remove the last tag, nothing typed |
| `close` | `Esc` | close the suggestions, or leave the tags |
<!-- /actions -->

## Mouse

Click the field to put the cursor in it. Click a chip to remove it, or its `x`. Click a match to add it. Paste with the terminal's paste to add many at once. The wheel scrolls the matches when there are more than fit.

:::{admonition} Not built yet
:class: planned
The wheel over the matches isn't built yet: `Down` and `Up` scroll them.
:::

## Events

| event | carries | when |
|---|---|---|
| `TagAdded` | `tag` | a chip was made |
| `TagRemoved` | `tag` | a chip was removed or taken back into the field |
| `TagRejected` | `text`, `reason` | something wasn't added: `Duplicate`, `Full`, `NotInList` or a failed rule |
| `TagsChanged` | `tags` | after any of those, with the whole list |

Like every component's events, they go up the tree and to the bus, and they're only built when something listens.

:::{admonition} Not built yet
:class: planned
Sending chips as FDC3 contexts, `.broadcast` and `.context`, and streaming an exposed tag input's changes aren't built yet.
:::

A tag input of things that mean something, like symbols, can send each chip you add as an FDC3 context on its channel, `.broadcast(Broadcast::OnAdd)` with `.context(|tag| ...)`, and the Table or Chart on the same channel follows ([FDC3](../fdc3/index.md)). It's off unless you ask. An exposed one streams its changes as JSON lines, `{"tags":"labels","added":"ui","all":["bug","ui"]}`.

## Accessibility

A screen reader hears each chip as its name and `remove`, and the count as `3 of 5 labels`. The state of a chip is words: `x` on the chip you're on, a red chip with a line starting `ERROR`, `FULL`, `NO MATCH`, and `NOTE` for a repeat. Nothing needs colour. Everything the mouse does the keyboard does.

## Made from

New in i3tui. It's [Input](input.md) and the completion panel [Select](select.md) uses, with chips like [Badge](../components/badge.md).
