# Stepper

:::{admonition} Not built yet
:class: planned
This page shows the API as designed. The code doesn't have it yet.
:::

A form in steps. The steps run along the top, the ones you've finished say `DONE`, the one you're on is a chip and the rest are muted. Each step is checked before you go on, and you can go back to the ones you've done.

## Example

![Stepper drawn in the i3tui theme](../img/components/stepper.svg)

```text
┌─ new server ─────────────────────────────────────────────────────────┐
│ DONE Account      2 Network      3 Review                            │
│                                                                      │
│  Host                               Port                             │
│ ┌────────────────────────────────┐ ┌───────────────────────────────┐ │
│ │ build-01.example.com▏          │ │ 5432                          │ │
│ └────────────────────────────────┘ └───────────────────────────────┘ │
│  The name the server answers to.                                     │
│                                                                      │
│                                                                      │
│  Back   Next                 Ctrl+p back  Ctrl+n next    Step 2 of 3 │
└──────────────────────────────────────────────────────────────────────┘
```

```rust,compile_fail
Stepper::new()
    .title("new server")
    .step(Step::new("Account").content(account_fields()))
    .step(
        Step::new("Network")
            .content(network_fields())
            .validate(|v: &Values| v.check_port("port")),
    )
    .step(Step::new("Review").content(review()))
    .finish("Create")
    .on_done(move |v| create_server(v))
```

## Parts

- **The steps**: on a shaded band across the top. A finished step is the word `DONE` in green and its name. The current step is its number and name on a Tron cyan block. The rest are muted, with their number.
- **The body**: the current step's fields. It's any component, usually a [Form](form.md)'s fields.
- **The bar**: a shaded band along the bottom with `Back`, `Next` (`Create` on the last step), and where you are, `Step 2 of 3`. The keys show at `Md` and up.
- **No border**: with `.border(Border::None)` the stepper's name goes to its parent's top line or its bar, and focus shows by the focused field's glow, or the thin `▏` bar. See [Borders on or off](../customize/look.md#borders-on-or-off).

## The steps

A step is in one of four states, each with a word or a mark, so none rests on colour:

| state | looks like |
|---|---|
| done | `DONE` in green, then its name |
| current | its number and name on a cyan block |
| to do | its number and name, muted |
| optional | `OPTIONAL` after its name, in muted bold; you can go past it without filling it in |

A step that failed its check carries a red `E:1` block, the count of its fields in error.

## Checking a step

`Next` checks the step you're on with the form's validation (see [Validation](validation.md)) before it moves on. If a field is wrong, you stay where you are, the field shows what's wrong, and the focus goes to the first field in error. `Next` stays enabled, so there's always something to press, and the bar says how many fields to fix.

![stepper error](../img/components/stepper-error.svg)

<!-- svg: stepper-error -->
```text
┌─ new server ─────────────────────────────────────────────────────────┐
│ DONE Account      2 Network  E:1      3 Review                       │
│                                                                      │
│  Host                               Port                             │
│ ┌────────────────────────────────┐ ┌───────────────────────────────┐ │
│ │ build-01.example.com           │ │ 99999▏                        │ │
│ └────────────────────────────────┘ └───────────────────────────────┘ │
│                                     ERROR Port is 1 to 65535         │
│                                                                      │
│                                                                      │
│  Back   Next                                    Fix 1 field to go on │
└──────────────────────────────────────────────────────────────────────┘
```

The Port is out of range. Its border is red and the line under it says `ERROR` and what's wrong, and the step carries `E:1`. Fix it and `Next` goes on.

Going back is never checked, so you can leave a step half done. Everything you typed is kept, in every step, until the stepper is done or cancelled. A step can also check itself with `.validate(f)` for rules that span fields, or ask your code, which can be async, like whether a name is free.

## Going back

`Back` goes to the step before. Clicking a `DONE` step goes straight to it, and so does `Ctrl+p`, and the keys on the steps row below. By default you can only go forward one step at a time and only to a step you've already reached. `.linear(false)` lets you jump to any step, and a skipped step is checked when you finally press `Create`.

The last step is usually a review. It lists what you entered, each with an `Edit` that goes back to that step. `Create` checks every step again, and if an earlier one fails it takes you there.

![stepper review](../img/components/stepper-review.svg)

<!-- svg: stepper-review -->
```text
┌─ new server ─────────────────────────────────────────────────────────┐
│ DONE Account     DONE Network      3 Review                          │
│                                                                      │
│  Account    ada@example.com                                  Edit    │
│  Host       build-01.example.com                             Edit    │
│  Port       5432                                             Edit    │
│  Region     eu-west                                          Edit    │
│                                                                      │
│  Edit goes back to that step. Create checks every step again.        │
│                                                                      │
│  Back   Create                                           Step 3 of 3 │
└──────────────────────────────────────────────────────────────────────┘
```

## Variants

The steps run along the top, or down the left. `.vertical(true)` puts them in a column with a muted line under each name, so the body has the rest of the width. It reads better when the step names are long or there are many of them.

![stepper vertical](../img/components/stepper-vertical.svg)

<!-- svg: stepper-vertical -->
```text
┌─ new server ─────────────────────────────────────────────────────────┐
│                            Host                                      │
│ DONE Account              ┌───────────────────────────────────────┐  │
│      ada@example.com      │ build-01.example.com▏                 │  │
│                           └───────────────────────────────────────┘  │
│  2 Network                 Port                                      │
│   host and port           ┌───────────────────────────────────────┐  │
│                           │ 5432                                  │  │
│ 3 Tags  OPTIONAL          └───────────────────────────────────────┘  │
│   labels for filtering                                               │
│                                                                      │
│ 4 Review                                                             │
│                            Back   Next                  Step 2 of 4  │
└──────────────────────────────────────────────────────────────────────┘
```

A step can be `.optional(true)`, which adds the word `OPTIONAL` after its name and lets you go past it with nothing in it.

## Options

| builder method | type | default | does |
|---|---|---|---|
| `Stepper::new()` | |  | an empty stepper |
| `.title(s)` | `impl Into<String>` | none | the name on the border |
| `.step(s)` | `Step` |  | add a step, in order |
| `Step::new(name)` | `impl Into<String>` |  | a step's name |
| `Step::content(c)` | `impl Component` |  | the step's fields |
| `Step::describe(s)` | `impl Into<String>` | none | the muted line under the name at `Lg` and when vertical |
| `Step::validate(f)` | `Fn(&Values) -> Result` | the form's rules | an extra check before going on |
| `Step::optional(b)` | `bool` | `false` | can be left empty |
| `.vertical(b)` | `bool` | `false` | the steps in a column at the left |
| `.linear(b)` | `bool` | `true` | only to steps you've reached |
| `.current(i)` | `usize` | `0` | set the step from your own state |
| `.on_done(f)` | `Fn(Values)` | none | called with every step's values when the last step's button is pressed |
| `.finish(s)` | `impl Into<String>` | `Done` | the last step's button |
| `.persist(name)` | `&str` | none | keep the draft and the step with the app's [persisted state](../kernel/persistence.md) |
| `.draggable(b)` | `bool` | `false` | not its own; in a Modal or another floating container, it's the floating container around it that moves |
| `.expose(name)` | `&str` | none | lets programs outside the app read the step and the values through the control socket |

Plus the [common options](../kernel/composition.md#common-options).

## Responsive

The steps shorten as the pane narrows, and fields that sat side by side stack. Where there's height, `Xs` turns the steps into a column.

`Xs`, 36 columns: only the current step is named, with `2 of 3` at the right, and the fields stack.

![stepper xs](../img/components/stepper-xs.svg)

<!-- svg: stepper-xs -->
```text
┌─ new server ─────────────────────┐
│  2 Network               2 of 3  │
│                                  │
│  Host                            │
│ ┌──────────────────────────────┐ │
│ │ build-01▏                    │ │
│ └──────────────────────────────┘ │
│  Port                            │
│ ┌──────────────────────────────┐ │
│ │ 5432                         │ │
│ └──────────────────────────────┘ │
│                                  │
│  Back   Next                     │
│                                  │
└──────────────────────────────────┘
```

`Sm`, 60 columns: the done steps are `DONE` and their number, the current one has its name, the rest are numbers. Two fields fit in a row.

![stepper sm](../img/components/stepper-sm.svg)

<!-- svg: stepper-sm -->
```text
┌─ new server ─────────────────────────────────────────────┐
│ DONE 1    2 Network    3                                 │
│                                                          │
│  Host                        Port                        │
│ ┌─────────────────────────┐ ┌─────────────────────────┐  │
│ │ build-01▏               │ │ 5432                    │  │
│ └─────────────────────────┘ └─────────────────────────┘  │
│                                                          │
│                                                          │
│                                                          │
│  Back   Next                                 Step 2 of 3 │
└──────────────────────────────────────────────────────────┘
```

`Md`, 100 columns: every step is named, and the bar shows its keys.

![stepper md](../img/components/stepper-md.svg)

<!-- svg: stepper-md -->
```text
┌─ new server ─────────────────────────────────────────────────────────────────────────────────────┐
│ DONE Account      2 Network      3 Review                                                        │
│                                                                                                  │
│  Host                                              Port                                          │
│ ┌──────────────────────────────────────────────┐  ┌────────────────────────────────────────────┐ │
│ │ build-01.example.com▏                        │  │ 5432                                       │ │
│ └──────────────────────────────────────────────┘  └────────────────────────────────────────────┘ │
│  The name the server answers to.                                                                 │
│                                                                                                  │
│                                                                                                  │
│  Back   Next                                            Ctrl+p back  Ctrl+n next     Step 2 of 3 │
└──────────────────────────────────────────────────────────────────────────────────────────────────┘
```

`Lg`, 140 columns: a second muted row says what each step is for, and the body has room for three fields in a row.

![stepper lg](../img/components/stepper-lg.svg)

<!-- svg: stepper-lg -->
```text
┌─ new server ─────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ DONE Account            2 Network            3 Review                                                                                    │
│ who you sign in as      where it runs        check it and create it                                                                      │
│                                                                                                                                          │
│  Host                                          Port                                      Region                                          │
│ ┌──────────────────────────────────────────┐  ┌──────────────────────────────────────┐  ┌─────────────────────────────────────────────┐  │
│ │ build-01.example.com▏                    │  │ 5432                                 │  │ eu-west ▾                                   │  │
│ └──────────────────────────────────────────┘  └──────────────────────────────────────┘  └─────────────────────────────────────────────┘  │
│  The name the server answers to.                                                                                                         │
│                                                                                                                                          │
│                                                                                                                                          │
│  Back   Next                                                                          Ctrl+p back  Ctrl+n next               Step 2 of 3 │
│                                                                                                                                          │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

### Tall and narrow

At 36 columns and about 24 rows, there's height to spare, so the steps become a column, each on its own row and all named.

![stepper tall xs](../img/components/stepper-tall-xs.svg)

<!-- svg: stepper-tall-xs -->
```text
┌─ new server ─────────────────────┐
│ DONE Account                     │
│  2 Network                       │
│ 3 Review                         │
│                                  │
│  Host                            │
│ ┌──────────────────────────────┐ │
│ │ build-01▏                    │ │
│ └──────────────────────────────┘ │
│  Port                            │
│ ┌──────────────────────────────┐ │
│ │ 5432                         │ │
│ └──────────────────────────────┘ │
│  Region                          │
│ ┌──────────────────────────────┐ │
│ │ eu-west ▾                    │ │
│ └──────────────────────────────┘ │
│  2 of 3                          │
│                                  │
│                                  │
│                                  │
│  Back   Next                     │
│                                  │
└──────────────────────────────────┘
```

## With other components

In a [Modal](../components/modal.md) the stepper has no border of its own, because the modal's panel is the frame. Its title is the modal's, and the app behind is dimmed.

![stepper with modal md](../img/components/stepper-with-modal-md.svg)

<!-- svg: stepper-with-modal-md -->
```text
                                                                                                    
  AAPL   Apple       188.77   -0.91    37217                                                        
  MSFT   Microsoft   4  New server                                                                  
  NVDA   Nvidia      1  DONE Account     2 Network     3 Review                                     
  AMZN   Amazon      1                                                                              
  IBM    IBM         1  Host                                                                        
  Servers  build-01  b   build-01.example.com▏                                                      
  Quotes  live  3/5  C                                                                              
  AAPL   Apple       1  Port                                                                        
  MSFT   Microsoft   4   5432                                                                       
  NVDA   Nvidia      1                                                                              
  AMZN   Amazon      1   Back    Next                            Step 2 of 3                        
  IBM    IBM         1                                                                              
                                                                                                    
                                                                                                    
                                                                                                    
```

On the last step, `Create` can start work that shows a [Progress](../components/progress.md) bar. While it runs `Back` and `Create` are muted and the bar says `WAIT`, so nothing is pressed twice.

![stepper with progress sm](../img/components/stepper-with-progress-sm.svg)

<!-- svg: stepper-with-progress-sm -->
```text
┌─ new server ─────────────────────────────────────────────┐
│ DONE Account   DONE Network   DONE Review                │
│                                                          │
│ Creating build-01  62 %                                  │
│                                                          │
│ INFO pulling image, 3 of 5 layers                        │
│ INFO network ready                                       │
│                                                          │
│                                                          │
│                                                          │
│  Back   Create                        WAIT  creating     │
└──────────────────────────────────────────────────────────┘
```

## Keys

| keys | does |
|---|---|
| `Tab`, `Shift+Tab` | the next and last field, and from the last field to `Next` |
| `Enter` | in the last field of a step, `Next` |
| `Ctrl+n`, `Ctrl+p` | `Next` and `Back` from anywhere, even while you type |
| `Ctrl+s` | on the last step, `Create` |
| `Shift+Tab` from the first field | to the steps row |
| `h`, `l` | on the steps row, the step before and after |
| `Enter` | on the steps row, go to that step if you can |
| `:` | on the steps row, the command line: `stepper next`, `stepper back`, `stepper goto NAME` |
| `Esc` | from the steps row, back to the fields; in a [Modal](../components/modal.md), close it |

While you type in a field, `h`, `l` and `:` are characters.

## Mouse

Click a `DONE` step to go back to it. Click `Back` and `Next`. A step ahead of you that you can't go to yet doesn't react, and the bar says why. The wheel scrolls the step's body when it's taller than the pane.

## Events

| event | carries | when |
|---|---|---|
| `StepChanged` | `from`, `to` | you moved to another step |
| `StepBlocked` | `step`, `errors` | `Next` found fields in error |
| `StepperDone` | `values` | `Create` passed every check |
| `StepperCancelled` | `step` | it was closed before the end |

Like every component's events, they go up the tree and to the bus, and they're only built when something listens. An exposed stepper streams them as JSON lines, `i3tui stream new-server steps`, with the values of the steps you've finished, so a script outside the app can follow a form as it's filled in.

## Accessibility

Every step has a state in words: `DONE`, a number, or `OPTIONAL`, and errors are `E:1` and a line that starts with `ERROR`, so none of it needs colour. A screen reader hears the position, `step 2 of 3, Network`, when the step changes, and the errors when `Next` is blocked. The focus goes to the first field in error.

## Made from

New in i3tui. It uses the [Form](form.md)'s fields and validation.
