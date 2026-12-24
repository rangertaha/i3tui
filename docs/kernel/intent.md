# Intent

An app can learn how a person moves between its components and guess where they'll go next. It's in `i3tui-intent` and is off until you turn it on.

## What it watches

Every component is known three ways:

| Level | Name | Example |
|---|---|---|
| `kind` | its type | `DataTable` |
| `id` | type and the id given with `.id(..)` | `DataTable@articles` |
| `key` | type and its key | `DataTable#list` |

A component with no id or key of its own takes the nearest one above it. With none at all, it's known by its type.

Each time the focus moves, the move is counted in three transition matrices, one per level. Each holds `P(to | from)`. Counts fade a little each time their row is added to (`keep`, 0.995), so what a person does now outweighs what they did long ago. A move never seen still has a small chance (`smoothing`).

The guess comes from the finest level that has seen at least three moves out of the current component: by key first, then id, then type. If a hidden Markov model has been trained, its expectation is blended in (60% matrix, 40% model). It also says what the person seems to mean to do.

## The initial matrix

A new app isn't blank. `Model::initial()` starts from the matrix shipped in the crate, `initial.json`. It holds how people move between i3tui's own component types: from a navbar to a table, from a table to its drawer, from a form to its inputs.

An app adds its own, at any level, in the same shape:

```rust
use i3tui::intent::Model;

let model = Model::initial().with_initial(r#"{
  "id": { "DataTable@articles": { "Drawer@reader": 6, "Navbar@tabs": 2 } }
}"#)?;
```

Learnt moves are added to these counts. The initial matrix is where it starts, not a limit.

## Turn it on

```rust
use i3tui::app::Intent;
use i3tui::intent::Model;

let file = config_dir.join("models/intent.json");
let model = Model::load_or(&file, Model::initial)?;
let intent = Intent::new(model)
    .model_file(&file)       // saved every 50 moves and as the app ends
    .standout(true);         // paint the guess
App::builder().intent(intent.clone()).root(app()).run()?;
```

Keep a clone to read the guess from your own components:

```rust
if let Some(g) = intent.guess() {
    // g.component.kind, .id, .key, .path; g.level; g.chance; g.intent
}
```

| Builder | Default | What it does |
|---|---|---|
| `model_file(path)` | none | Where the model is saved as it learns |
| `recording(Recorder::open(dir)?)` | off | Writes each move to `dir/focus.jsonl`, to train on |
| `learning(bool)` | on | Whether moves are added to the model |
| `standout(bool)` | off | Paints the guess; `set_standout` turns it on or off as the app runs |
| `colour(Color)` | dark grey | The ground the guess is painted with |
| `at_least(f64)` | 0.35 | The least chance that's painted |

The guess is painted after the frame is drawn, over cells left at the terminal's own ground, so a component's own colours stay. It isn't painted when it's the component that already has focus.

## Use the guess

The point is to be ready for the next component before the person gets there.

- **Get ready for it.** `on_guess` is called each time the component guessed changes, not when only its chance does. Load, cache or free what that component needs there:

  ```rust
  let intent = Intent::new(model).on_guess(|g| preload(&g.component));
  ```

- **Show its keys.** Once the guessed component has been drawn, `guess().keys` holds its shortcut keys and what each does, as the keymap has them after any remap. Show them as hints for the move about to happen.
- **Show the way on.** `path(5)` gives the likeliest next components, up to five, each with the chance of getting that far, with no component twice. Show it as a path (`/drawer/reader/list`).
- **Go there.** `focus_next()` moves the focus to the guess on the next frame, or to the first thing inside it that takes focus. Bind it to a key.
- **Go back.** `focus_back()` moves the focus back to where it was before, a step at a time along the way it came, up to 64 steps; `steps_back()` says how many there are. With `focus_next()` it walks the path back and on.

The guess is never the component that has the focus, nor one that holds it, such as the drawer around the reader you're in.

## Train the hidden Markov model

Recorded runs (`recording(..)`) train a model of intent offline:

```rust
use i3tui::intent::{Level, Model, record};

let runs = record::runs(&debug_dir)?;          // split at 5-minute pauses
let mut model = Model::load_or(&file, Model::initial)?;
model.train(&runs, Level::Key, 5, 100, |r| println!("{} {:.4}", r.round, r.score));
model.save(&file)?;
```

Training adds the runs' moves to the matrices. It also fits a hidden Markov model of `states` intents with Baum-Welch at the chosen level. Each intent is named after the component it goes to most.

## The kernel's part

The kernel reports the focused component and where it was laid out. Anything can use these, not just intent:

```rust
let c = kernel.focused_component(view);   // FocusedComponent { kind, id, key, path }
let rect = kernel.rect_of(&c.path);       // on the screen
let keys = kernel.keys_at(&c.path);       // its keys, after any remap
kernel.focus_path(view, &c.path);         // focus it, or the first thing in it
```

`kind` is the component that names its keys, such as a `DataTable`, not the rows it draws with. Its id and key are the nearest ones from there up. In a key, three or more digits in a row count as one (`view-article-N`), so a key that holds a record's id doesn't make every record its own state.

## Teach the keys

`Tutor` is a game that teaches an app's keys. Each lesson lights up a part of the screen, a row, a tab, a button, a field, and shows the keys that get there. The next lesson comes only when the focus gets there, by the keys or any other way.

```rust
use i3tui::app::{App, Intent, Lesson, Tutor};
use i3tui::intent::Model;

let intent = Intent::new(Model::initial());
let tutor = Tutor::new(vec![
    Lesson::new("list", "j j j", "j moves down the list"),
    Lesson::new("drawer", "Enter", "Enter opens the row"),
])
.learning_from(intent.clone())
.on_step(|step| {
    // Show it: step.lesson.says, step.lesson.keys, or None when it ends.
});
let app = App::new("news").intent(intent).tutor(tutor.clone());
tutor.start();
```

- **Targets.** A lesson's target is an id, a key, or a piece of a path such as `Tabs` or `DataTable#list`. The outermost part that matches is lit: its edge on the tutor's colour (magenta by default, `.colour(c)`), bold, so what's inside still reads.
- **What you do most.** With `.learning_from(intent)`, the intent learns the keys typed between moves of the focus, counted for each way from one component to another. The tutor teaches those first: from where the focus is, the way most taken that's on screen and was taken at least twice, with the keys that most often took it there. Up to five a game; the app's own lessons fill in the rest. `intent.ways_from(path)` gives them, likeliest first.
- **Playing.** `start()`, `stop()`, `skip()` and `playing()`. `on_step` is told each new step, and `None` once it ends: all done or stopped. A `Step` says how many lessons were done, how many of the app's are left, and whether this one came from the model (`learnt`).
