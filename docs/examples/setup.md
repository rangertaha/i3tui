# Settings wizard

A four-step setup: account, theme, keys, done. It uses Form controls, checks each field as you type, steps through with Pagination, and shows problems in an Alert. It shows off forms, validation, and a live preview that redraws with the theme you're picking.

## The screen

At 100 columns (md), the form and a live preview side by side:

```text
 Setup                                    ‹ 1 Account  [2 Theme]  3 Keys  4 Done ›                  
────────────────────────────────────────────────────────────────────────────────────────────────────
 ⚠ Accent must be a colour like #1f6f7d or a name like teal.                                        
┏━ Theme ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓┌─ Preview ────────────────────────────┐
┃ Theme          ( ) bootstrap-light  (●) i3tui            ┃│ ┌─ Card ───────────────────────┐     │
┃                ( ) tron  ( ) amber  ( ) mono             ┃│ │ primary  [ Button ]          │     │
┃                                                          ┃│ │ ▸ Alert: saved               │     │
┃ Accent         [ #1f6f7d          ]  ERROR not a colour  ┃│ │ Badge [3]  ████░░ 66%        │     │
┃                                                          ┃│ └──────────────────────────────┘     │
┃ Breakpoints    sm [ 60 ]  md [ 100 ]  lg [ 140 ]         ┃│                                      │
┃                                                          ┃│ Shown at md (100 cols)               │
┃ Font glyphs    [✓] box drawing   [ ] nerd font           ┃│                                      │
┃                                                          ┃│                                      │
┃                [ Back ]                  [ Next ]        ┃│                                      │
┃                                                          ┃│                                      │
┃                                                          ┃│                                      │
┃                                                          ┃│                                      │
┃                                                          ┃│                                      │
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛└──────────────────────────────────────┘
 Tab next field   Enter next step   Esc back                                  2 of 4                
```

At 60 columns (sm), the preview moves behind `p` and fields go two to a line:

```text
 Setup        ‹  [2 Theme]  ›                      2 of 4   
────────────────────────────────────────────────────────────
 ⚠ Accent must be a colour like #1f6f7d.                    
┏━ Theme ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃ Theme     (●) i3tui                                      ┃
┃           ( ) bootstrap-light  ( ) more…                 ┃
┃ Accent    [ #1f6f7d     ]  ERROR                         ┃
┃ sm [ 60 ]  md [ 100 ]  lg [ 140 ]                        ┃
┃ [✓] box drawing   [ ] nerd font                          ┃
┃                                                          ┃
┃ [ Back ]                            [ Next ]             ┃
┃                                                          ┃
┃                                                          ┃
┃                                                          ┃
┃                                                          ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
 p preview                                                  
```

At 40 columns (xs), one field to a line, breakpoints in a sub-page:

```text
 Setup    ‹ 2 of 4 ›                    
────────────────────────────────────────
 ⚠ Accent must be a colour.             
┏━ Theme ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓
┃ Theme                                ┃
┃ (●) i3tui                            ┃
┃ ( ) bootstrap-light                  ┃
┃ Accent                               ┃
┃ [ #1f6f7d          ]  ERROR          ┃
┃ Breakpoints  ›                       ┃
┃ [✓] box drawing                      ┃
┃                                      ┃
┃ [ Back ]          [ Next ]           ┃
┃                                      ┃
┃                                      ┃
┃                                      ┃
┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛
```

At lg and up the preview shows the same Card at sm, md and lg widths side by side. At xl the steps list sits on the left.

## Container tree

```text
App
└── Container::fixed()                    capped at the breakpoint's width
    ├── Pagination "steps"                ‹ 1 2 3 4 ›
    ├── Alert (danger)                    when a field is wrong
    └── Row
        ├── Col(12).md(7) ── Form "Theme"
        │   ├── Radio "theme"
        │   ├── Input "accent"            checked as you type
        │   ├── Input × 3 "breakpoints"
        │   ├── Check "glyphs"
        │   └── ButtonGroup Back / Next
        └── Col(12).md(5) ── Card "Preview"   .hidden_below(Md)
            └── Provider<Theme> (the draft theme)
```

## Code sketch

```rust
fn setup(cx: &mut Cx, saved: &Settings) -> Element {
    let step = cx.use_state(|| Step::Account);
    let draft = cx.use_state(|| saved.clone());
    let errors = cx.use_memo(draft.version(), || draft.get().validate());

    Container::fixed()
        .child(
            Pagination::new(Step::ALL.len())
                .current(step.get().index())
                .labels(Step::ALL.iter().map(Step::label))
                .on_change(move |i| step.set(Step::ALL[i])),
        )
        .child(
            Alert::new(errors.first().map(ToString::to_string).unwrap_or_default())
                .variant(Variant::Danger)
                .hidden(errors.is_empty()),
        )
        .child(match step.get() {
            Step::Theme => component(theme_step, (draft, errors.clone())),
            Step::Keys => component(keys_step, draft),
            Step::Account => component(account_step, draft),
            Step::Done => component(done_step, (draft.get(), saved.clone())),
        })
        .into()
}

fn theme_step(cx: &mut Cx, (draft, errors): &(State<Settings>, Errors)) -> Element {
    let draft = *draft;
    let preview = cx.use_memo(draft.version(), || Theme::from_settings(&draft.get()));

    Row::new()
        .child(Col::new(12).md(7).child(
            Form::new()
                .child(Radio::new("Theme", THEMES).selected(draft.get().theme).on_change(move |t| draft.update(|d| d.theme = t)))
                .child(
                    Input::new().label("Accent").value(draft.get().accent.clone())
                        .invalid(errors.get("accent"))
                        .on_change(move |s| draft.update(|d| d.accent = s)),
                )
                .child(Check::new("Box drawing").checked(draft.get().box_drawing).on_change(move |b| draft.update(|d| d.box_drawing = b)))
                .child(ButtonGroup::new().button("Back", Variant::Secondary, ..).button("Next", Variant::Primary, ..)),
        ))
        .child(Col::new(12).md(5).hidden_below(Md).child(
            Provider::new(preview).child(Card::new().title("Preview").child(sample_components())),
        ))
        .into()
}
```

## Keys

| key | does |
|---|---|
| `Tab`, `Shift+Tab` | next, previous field |
| `Space` | toggle a Check, pick a Radio |
| `←`, `→` | move within a Radio group |
| `Enter` | next step, when the step is valid |
| `Esc` | previous step |
| `p` | open the preview below md |

## State and data

- The draft is state at the root, so moving between steps keeps everything you typed.
- Validation runs in `use_memo` keyed by the draft's version: once per change, never per frame.
- The preview gets the draft theme through a `Provider`, so only the preview subtree redraws with it. The rest of the wizard keeps the saved theme until you finish.
- Saving at the end writes TOML on tokio and shows a Toast when it's done.

## Speed

- Typing in a field re-renders that Input and the Alert, nothing else.
- Changing the theme redraws the preview only. It's one Provider swap, not a restyle of the whole app.
- The form has fewer than 30 containers, so every frame is well under the budget.

## Uses

Container, Pagination, Alert, Form, Radio, Input, Check, ButtonGroup, Card, Provider, Toast. Modules: layout, theme, widgets, app.
