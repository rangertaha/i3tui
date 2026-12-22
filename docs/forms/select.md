# Select

Pick one option, or several, from a list that opens under the field. The field is also a search box, so you can type to find the option you want.

## Example

![Select drawn in the i3tui theme](../img/components/select.svg)

```text
Theme
┌──────────────────────────────┐
│ bo_                    2 / 5 │
│▌bootstrap-dark               │
│ bootstrap-light              │
└──────────────────────────────┘
```

```rust
# use i3tui::components::Select;
# use i3tui::kernel::{Cx, Element};
# fn theme_picker(cx: &mut Cx, _: &()) -> Element {
# let theme = cx.use_state(|| 0usize);
Select::new(["i3tui", "bootstrap-dark", "bootstrap-light", "amber", "mono"])
    .label("Theme")
    .selected(theme.get())
    .on_change(move |i| theme.set(i))
#     .into()
# }
```

![Drawn by the code](../img/shots/component-select.svg)


## Searching

Closed, it's a field with the chosen option and `▾`.

![select closed](../img/components/select-closed.svg)

<!-- svg: select-closed -->
```text
Theme
┌──────────────────────────────┐
│ i3tui                      ▾ │
└──────────────────────────────┘
```

Open it and the field turns into a search box: the darker field ground, the cursor, and how many options match out of how many there are. With nothing typed it lists them all, the chosen one marked. The list is a dark panel with a thin glowing edge under the field, like a menu, and the marked option glows.

![select open](../img/components/select-open.svg)

<!-- svg: select-open -->
```text
Theme                           
┌──────────────────────────────┐
│ _                      5 / 5 │
└──────────────────────────────┘
  i3tui                         
  bootstrap-dark                
  bootstrap-light               
  amber                         
  mono                          
```

Type and the list keeps only what matches, best first, with the matched letters in orange, like the example above. The letters you type must come in order but not together, so `bl` finds `bootstrap-light`. A match at the start of the option comes first, then at the start of a word, then anywhere. Typing on a closed Select opens it and starts the search. `Enter` picks the marked option, `Esc` closes it and keeps what was chosen.

## Variants

It takes no variant. Validation colours its border.

With `.multi(true)` each option has a check, `Enter` or `Space` toggles it, and the field shows `3 chosen` where the count of matches would be. Search works the same.

![select multi](../img/components/select-multi.svg)

<!-- svg: select-multi -->
```text
Regions                         
┌──────────────────────────────┐
│ _                   3 chosen │
└──────────────────────────────┘
  [x] eu-west-1                 
  [x] eu-central-1              
  [ ] us-east-2                 
  [x] ap-south-1                
```

When nothing matches, the list says so and `Enter` does nothing.

![select empty](../img/components/select-empty.svg)

<!-- svg: select-empty -->
```text
Theme                           
┌──────────────────────────────┐
│ xyz_                   0 / 5 │
└──────────────────────────────┘
  No option matches.            
```

Near the bottom of the screen the list opens above the field. The best match stays next to the field, so your eye doesn't move.

![select above](../img/components/select-above.svg)

<!-- svg: select-above -->
```text
  bootstrap-light               
  bootstrap-dark                
┌──────────────────────────────┐
│ bo_                    2 / 5 │
└──────────────────────────────┘
```

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Select::new(options)` | `impl IntoIterator<Item = impl Into<String>>` |  | the options |
| `.selected(i)` | `usize` | `0` | the chosen option |
| `.multi(b)` | `bool` | `false` | choose several; shows `3 chosen` |
| `.search(b)` | `bool` | `true` | the field is a search box when open |
| `.matcher(m)` | `Matcher` | `Fuzzy` | `Fuzzy`, `Prefix` or `Contains` |
| `.chosen(is)` | `impl IntoIterator<Item = usize>` | none | the chosen options, when multi |
| `.label(s)` | `impl Into<String>` | none | above the field |
| `.width(n)` | `u16` | its column, 40 from `Md` | the field this many cells wide |
| `Select::bind(field, options)` | `Field<usize>` or `Field<String>` |  | one field of a form's value ([Form](form.md)) |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

The list opens under the field, or over it when there's no room below. Below `Sm` it opens full width as a Modal. The field is as wide as its column and the list is as wide as the field.

`Xs`, 36 columns: the list is a Modal across the width, titled with the label. The search box is its first row.

![select xs](../img/components/select-xs.svg)

<!-- svg: select-xs -->
```text
 Theme                              
 _                          5 / 5   
  i3tui                             
  bootstrap-dark                    
  bootstrap-light                   
  amber                             
  mono                              
```

`Sm`, 60 columns: the list opens under the field, as wide as it.

![select sm](../img/components/select-sm.svg)

<!-- svg: select-sm -->
```text
Theme                                                       
┌──────────────────────────────────────────────────────────┐
│ bo_                                                2 / 5 │
└──────────────────────────────────────────────────────────┘
  bootstrap-dark                                            
  bootstrap-light                                           
```

`Md`, 100 columns: the field stops at 40 columns instead of stretching, and the list matches it. Help text can sit to the right.

:::{admonition} Not built yet
:class: planned
Help text beside the field isn't built yet: a Select takes no help text.
:::


![select md](../img/components/select-md.svg)

<!-- svg: select-md -->
```text
Theme                                                                     Changes apply as you move.
┌──────────────────────────────────────┐                                                            
│ bo_                            2 / 5 │                                                            
└──────────────────────────────────────┘                                                            
  bootstrap-dark                                                                                    
  bootstrap-light                                                                                   
```

`Lg`, 140 columns: the same, with nothing typed so every option shows.

![select lg](../img/components/select-lg.svg)

<!-- svg: select-lg -->
```text
Theme                                                                                                             Changes apply as you move.
┌──────────────────────────────────────┐                                                                                                    
│ _                              5 / 5 │                                                                                                    
└──────────────────────────────────────┘                                                                                                    
  i3tui                                                                                                                                     
  bootstrap-dark                                                                                                                            
  bootstrap-light                                                                                                                           
  amber                                                                                                                                     
  mono                                                                                                                                      
```

## With other components

A Select in a Modal, at `Md`. The Modal is 60 columns wide and the screen behind it is dimmed. The list opens inside the Modal and stays above its buttons.

![select with modal md](../img/components/select-with-modal-md.svg)

<!-- svg: select-with-modal-md -->
```text
 host              zone          state     uptime                                                   
                     Move server                                                                    
 alpha-1           e Name                                                                           
 alpha-2           e  ┌──────────────────────────────────────────────────────┐                      
 bravo-1           u  │ db-primary                                           │                      
 bravo-2           u  └──────────────────────────────────────────────────────┘                      
 charlie-1         a Region                                                                         
 charlie-2         a  ┌──────────────────────────────────────────────────────┐                      
 alpha-1           e  │ eu_                                           2 / 5 │                       
 alpha-2           e  └──────────────────────────────────────────────────────┘                      
 bravo-1           u   eu-west-1                                                                    
 bravo-2           u   eu-central-1                                                                 
 charlie-1         a                                                                                
 charlie-2         a                                           Cancel    Move                       
                                                                                                    
```

A Select as the rows-per-page control under a Table and a Pagination, in a Card, at `Sm`.

![select with pagination sm](../img/components/select-with-pagination-sm.svg)

<!-- svg: select-with-pagination-sm -->
```text
┌─ Jobs ───────────────────────────────────────────────────┐
│  NAME            STATE      TIME                         │
│  build           ● run      2m 10s                       │
│  test            ○ queued   -                            │
│  deploy          ○ queued   -                            │
│                                                          │
│ ┌──────────┐                                             │
│ │ 25     ▾ │  rows per page      ‹ Prev  1 [2] 3  Next › │
│ └──────────┘                                             │
└──────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `Enter`, `Space` | open it, when it's closed |
| type a letter | open it, when it's closed, and filter the options |
| arrows, `Ctrl+n`, `Ctrl+p` | the option below, above, while it's open |
| any other key | filter text while it's open, `j`, `k`, `Space`, `:` and `/` included |
| `Enter` | choose, while it's open |
| `Backspace` | take back a letter; with none left, show all |
| `Esc` | close it, nothing changed |

Closed, `j` and `k` don't open it.

<!-- actions: Select -->
`Select`'s actions, remapped in `[keys.select]` (see [Keys](../customize/app-config.md#keys)):

| action | keys | does |
|---|---|---|
| `pick` | `Enter` | open the list, or pick the option |
| `toggle` | `Space` | open the list, or tick the option |
| `next` | `Down`, `Ctrl-n`, `j` | the option below |
| `prev` | `Up`, `Ctrl-p`, `k` | the option above |
| `close` | `Esc` | close the list |
<!-- /actions -->

## Events

| callback | gets | when |
|---|---|---|
| `on_change` | `usize` | the choice changed |
| `on_choose` | `Vec<usize>` | a check changed, when multi; every chosen option in order |
| `on_search` | `&str` | what's typed changed, so you can load more options from somewhere else |

## Accessibility

No meaning rests on colour alone: the variant's word is always drawn. With `NO_COLOR` the component keeps its layout and weight, and selection shows as reversed text.

## Made from

ctm-widgets' `choice`.
