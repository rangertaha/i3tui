Making a UI, step by step
=========================

.. note::

   This page builds a small tiling application on the i3tui crates, a
   step at a time. Each step is an example that builds and runs:
   ``make example NAME=tutorial-1`` to ``make example NAME=tutorial-8``.
   The code here is copied from those files, and a test
   (``crates/i3tui-app/tests/tutorial.rs``) fails when a block no longer
   reads as its file, so the page can't drift from the code.

What you build on
-----------------

.. list-table::
   :header-rows: 1
   :widths: 22 78

   * - Crate
     - What a UI takes from it
   * - ``i3tui-core``
     - The tree of panes, commands, keymaps, the config: no drawing.
   * - ``i3tui-tiles``
     - The ``Manager`` an application holds, the ``Component`` trait a
       pane implements, the ``Components`` registry, the theme, and
       the chrome it draws (the bar, borders, help, command lines).
       ``ComponentPane`` hosts a tree of kernel components in a pane.
   * - ``i3tui-components``
     - Ready-made components (a table, a form, charts, a tree, a log
       view …), built on the kernel.
   * - ``i3tui-data``
     - Live data: sources, feeds, and the ``Waker`` that wakes the loop.
   * - ``i3tui-app``
     - The runner: ``i3tui_app::run`` owns the terminal and the loop, and
       drives an ``Application``.

Every diagram below has the same parts: the tree of what the
application holds, the boxes this step adds highlighted, and below it
what happens, in order, left to right.

Step 1: one pane that draws text
--------------------------------

.. image:: ../img/tutorial-1.svg
   :alt: Step 1: the Tutorial application holds a Manager and the Parts
         registry; a key goes through i3tui_app::run, Tutorial::event and
         Manager::update; a frame calls Hello::render.

A pane's content is a **component**: a title, and ``render``, which
draws into the inside of the pane. i3tui draws the border and the title.

.. from: crates/i3tui-app/examples/tutorial-1.rs#component

.. code-block:: rust

   /// What a pane shows: a greeting.
   struct Hello;

   impl Component for Hello {
       fn title(&self) -> Cow<'_, str> {
           Cow::Borrowed("hello")
       }

       /// `area` is the inside of the pane: its border is i3tui's to draw.
       fn render(&mut self, area: Rect, buf: &mut Buffer, _: &PaneView<'_>) {
           let room = usize::from(area.width.saturating_sub(1));
           buf.set_stringn(
               area.x + 1,
               area.y,
               "Hello from a pane.",
               room,
               Style::default(),
           );
       }
   }

The application says which components it can open, by name: a
**registry**, ``Components``. ``create`` makes one; ``saved`` is what
the component kept the last time (step 7).

.. from: crates/i3tui-app/examples/tutorial-1.rs#components

.. code-block:: rust

   /// The components the application can open, by name.
   struct Parts;

   impl Components for Parts {
       fn names(&self) -> Vec<String> {
           vec!["hello".to_owned()]
       }

       fn default_name(&self) -> String {
           "hello".to_owned()
       }

       fn title(&self, name: &str) -> Option<String> {
           (name == "hello").then(|| "Hello".to_owned())
       }

       fn create(
           &mut self,
           name: &str,
           _saved: Option<&serde_json::Value>,
       ) -> Option<Box<dyn Component>> {
           match name {
               "hello" => Some(Box::new(Hello)),
               _ => None,
           }
       }
   }

The **application** holds the ``Manager``. Every key, click and resize
is handed to it; what it asks of the application comes back as
effects: here only ``Exit``, which ``:q`` asks for.

.. from: crates/i3tui-app/examples/tutorial-1.rs#application

.. code-block:: rust

   /// The application: the manager it holds, and whether it is ending.
   struct Tutorial {
       manager: Manager,
       exiting: bool,
   }

   impl Application for Tutorial {
       type App = i3tui_tiles::NoApp;

       fn manager(&mut self) -> &mut Manager {
           &mut self.manager
       }

       /// Every key, click and resize goes to the manager; what it asks of
       /// the application comes back as effects.
       fn event(&mut self, event: i3tui_tiles::Event, _now: Instant) -> Flow {
           for effect in self.manager.update(event) {
               if matches!(effect, Effect::Exit) {
                   self.exiting = true;
               }
           }
           if self.exiting {
               Flow::Exit
           } else {
               Flow::Continue
           }
       }

       fn exiting(&self) -> bool {
           self.exiting
       }

       fn exit(&mut self) {
           self.exiting = true;
       }
   }

``main`` makes the manager over the default config and the registry,
opens the first pane with the command a person would type, and hands
the application to the runner.

.. from: crates/i3tui-app/examples/tutorial-1.rs#main

.. code-block:: rust

   fn main() {
       let mut app = Tutorial {
           manager: Manager::new(Config::default(), Box::new(Parts)),
           exiting: false,
       };
       // The first pane: what `:open hello` would open.
       let _ = app.manager.command("open hello");
       if let Err(why) = i3tui_app::run(&mut app) {
           eprintln!("{why:?}");
       }
   }

``make example NAME=tutorial-1``: one pane, ``Hello from a pane.``, and
``:q`` quits.

Step 2: panes tiled
-------------------

.. image:: ../img/tutorial-2.svg
   :alt: Step 2: workspace 1 holds split h of Hello and split v of Notes
         and Hello; open notes puts a pane beside the focus; $mod+h moves
         the focus.

Panes are laid out as a **tree**: a split holds its panes side by side
(``split h``) or one under another (``split v``). A component that
shows any text, made from a table of parts:

.. from: crates/i3tui-app/examples/tutorial-2.rs#component

.. code-block:: rust

   /// What a pane shows: lines of text under a title.
   struct Text {
       title: &'static str,
       lines: &'static [&'static str],
   }

   impl Component for Text {
       fn title(&self) -> Cow<'_, str> {
           Cow::Borrowed(self.title)
       }

       fn render(&mut self, area: Rect, buf: &mut Buffer, pane: &PaneView<'_>) {
           let room = usize::from(area.width.saturating_sub(1));
           for (y, line) in (area.y..area.bottom()).zip(self.lines) {
               buf.set_stringn(area.x + 1, y, line, room, Style::default());
           }
           // `pane` says how it is shown: here, whether it has the focus.
           if pane.focused && area.height > 1 {
               buf.set_stringn(
                   area.x + 1,
                   area.bottom() - 1,
                   "(focused)",
                   room,
                   Style::default(),
               );
           }
       }
   }

.. from: crates/i3tui-app/examples/tutorial-2.rs#components

.. code-block:: rust

   /// The components the application can open, by name.
   struct Parts;

   /// Each component: its name, its title, what it shows.
   const PARTS: [(&str, &str, &[&str]); 2] = [
       ("hello", "Hello", &["Hello from a pane."]),
       (
           "notes",
           "Notes",
           &["A second component.", "$mod+h j k l moves the focus."],
       ),
   ];

   impl Components for Parts {
       fn names(&self) -> Vec<String> {
           PARTS.iter().map(|(name, ..)| (*name).to_owned()).collect()
       }

       fn default_name(&self) -> String {
           "hello".to_owned()
       }

       fn title(&self, name: &str) -> Option<String> {
           PARTS
               .iter()
               .find(|(part, ..)| *part == name)
               .map(|(_, title, _)| (*title).to_owned())
       }

       fn create(
           &mut self,
           name: &str,
           _saved: Option<&serde_json::Value>,
       ) -> Option<Box<dyn Component>> {
           let (_, title, lines) = PARTS.into_iter().find(|p| p.0 == name)?;
           Some(Box::new(Text { title, lines }))
       }
   }

The layout is made with the commands a person types after ``:``. A new
pane opens beside the focused one; after ``split v``, under it.

.. from: crates/i3tui-app/examples/tutorial-2.rs#main

.. code-block:: rust

   fn main() {
       let mut app = Tutorial {
           manager: Manager::new(Config::default(), Box::new(Parts)),
           exiting: false,
       };
       // The same commands a person types after `:`. A pane opens beside the
       // focused one; `split v` makes the next one open under it.
       for command in ["open hello", "open notes", "split v", "open hello"] {
           let _ = app.manager.command(command);
       }
       if let Err(why) = i3tui_app::run(&mut app) {
           eprintln!("{why:?}");
       }
   }

``$mod+h`` / ``$mod+j`` / ``$mod+k`` / ``$mod+l`` move the focus; i3tui keeps
those keys, and the bar says where the focus is
(``ws 1 split h › split v › Hello 3``). The focused pane's border is
heavy, and ``pane.focused`` tells the component.

Step 3: keys of its own
-----------------------

.. image:: ../img/tutorial-3.svg
   :alt: Step 3: the keys 5 k are read by the NORMAL keymap, which takes
         counts, into an Act (up, count 5); Counter::act adds 5 and
         returns Outcome::Handled; the pane is drawn again.

A component lists its keys by **mode**: each key names an action and
says what it does, which the help (``?``) shows. i3tui reads the keys,
a count typed before them included, into an ``Act``, and hands it to
the focused pane's ``act``. ``Outcome::Handled`` says it took it, and
the pane is drawn again; ``Ignored`` lets i3tui try its own keys.
``pane.say`` puts a word on the pane's line.

.. from: crates/i3tui-app/examples/tutorial-3.rs#counter

.. code-block:: rust

   /// A number the person changes by keys.
   #[derive(Default)]
   struct Counter {
       count: i64,
   }

   impl Component for Counter {
       fn title(&self) -> Cow<'_, str> {
           Cow::Borrowed("counter")
       }

       fn render(&mut self, area: Rect, buf: &mut Buffer, _: &PaneView<'_>) {
           let room = usize::from(area.width.saturating_sub(1));
           let line = format!("count: {}", self.count);
           buf.set_stringn(area.x + 1, area.y, line, room, Style::default());
       }

       /// Its keys, by mode: each key names an action, said in the help.
       fn keymaps(&self) -> Keymaps {
           Keymaps {
               component: "counter".to_owned(),
               // `counts()`: a number typed first comes with the action.
               modes: vec![ModeMap::new("normal", "NORMAL").counts().binds([
                   Bind::act("k", "up", "count up"),
                   Bind::act("j", "down", "count down"),
                   Bind::act("r", "reset", "back to zero"),
               ])],
           }
       }

       /// A key's action, with the count typed before it (`5k`).
       fn act(&mut self, act: &Act, pane: &mut PaneCtx<'_>) -> Outcome {
           let by = i64::try_from(act.times()).unwrap_or(1);
           match act.action.as_str() {
               "up" => self.count += by,
               "down" => self.count -= by,
               "reset" => {
                   self.count = 0;
                   pane.say("reset");
               }
               _ => return Outcome::Ignored,
           }
           Outcome::Handled
       }
   }

It is registered as step 2's parts are (``"counter"`` in ``names``,
``title`` and ``create``). In the counter ``k`` counts up, ``j`` down,
``5k`` five up, ``r`` resets.

Step 4: components in a pane
----------------------------

.. image:: ../img/tutorial-4.svg
   :alt: Step 4: a ComponentPane holding i3tui-components' StreamTable sits
         under the counter; the keys j k h l s go to the table, and it
         sorts its rows.

i3tui-components has the parts a UI is usually made of: a table, a
form, a text area, date pickers, a tree, a log view, charts. They're
kernel **components**, the same ones an ``App::builder`` app is built
from (:doc:`quick-start`). ``ComponentPane`` hosts a tree of them in a
pane. It hands the tree the pane's keys, mouse, focus, size and theme,
and keeps tiling's ``$mod`` keys for tiling.

.. from: crates/i3tui-app/examples/tutorial-4.rs#table

.. code-block:: rust

   /// A table of people: a kernel `StreamTable`, its rows by key.
   fn people() -> ComponentPane {
       let table = StreamTable::new([Column::new("Name"), Column::number("Born")])
           .rows([
               json!({"key": "ada", "name": "Ada Lovelace", "born": 1815}),
               json!({"key": "alan", "name": "Alan Turing", "born": 1912}),
               json!({"key": "grace", "name": "Grace Hopper", "born": 1906}),
           ])
           // The pane draws the frame.
           .border(Border::None);
       // `ComponentPane` hosts a tree of components in a pane: it hands
       // the tree the pane's keys, mouse, focus, size and theme.
       ComponentPane::new("people", table).focus_first()
   }

``create`` returns ``Box::new(people())`` for ``"people"``. In the
table ``j`` / ``k`` move along the rows, ``h`` / ``l`` the columns,
``s`` sorts by the column. A hosted pane takes every plain key, so
``$mod+o s q`` quits from it. ``make example NAME=gallery`` shows more
components, a tab each.

Step 5: live data
-----------------

.. image:: ../img/tutorial-5.svg
   :alt: Step 5: a sample thread fills Samples and calls Waker::wake;
         the loop wakes, Live::stale is true, and Live::render draws
         the bars.

The loop sleeps until something happens. Work done elsewhere (a
thread, a feed reading a service) wakes it through i3tui-data's
**Waker**, and the pane that has more to show says so with ``stale``:

.. from: crates/i3tui-app/examples/tutorial-5.rs#data

.. code-block:: rust

   /// Samples taken in the background: the last few, and how many so far.
   #[derive(Default)]
   struct Samples {
       values: Mutex<Vec<u64>>,
       taken: AtomicU64,
   }

   /// Takes a sample twice a second on a thread of its own, and wakes the
   /// application's loop each time, which draws it at once.
   fn sample(samples: Arc<Samples>, waker: Waker) {
       const MULTIPLIER: u64 = 6_364_136_223_846_793_005;
       std::thread::spawn(move || {
           let mut seed: u64 = 7;
           loop {
               std::thread::sleep(Duration::from_millis(500));
               seed = seed.wrapping_mul(MULTIPLIER).wrapping_add(1);
               {
                   let mut values = samples
                       .values
                       .lock()
                       .unwrap_or_else(PoisonError::into_inner);
                   values.push(seed >> 61);
                   if values.len() > 60 {
                       values.remove(0);
                   }
               }
               samples.taken.fetch_add(1, Ordering::Relaxed);
               waker.wake();
           }
       });
   }

   /// The samples as bars, and how many were taken.
   struct Live {
       samples: Arc<Samples>,
       /// How many there were when it last drew.
       drawn: u64,
   }

   impl Component for Live {
       fn title(&self) -> Cow<'_, str> {
           Cow::Borrowed("live")
       }

       fn render(&mut self, area: Rect, buf: &mut Buffer, _: &PaneView<'_>) {
           const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
           self.drawn = self.samples.taken.load(Ordering::Relaxed);
           let values = self
               .samples
               .values
               .lock()
               .unwrap_or_else(PoisonError::into_inner);
           let bars: String = values
               .iter()
               .filter_map(|value| BARS.get(usize::try_from(*value).ok()?))
               .collect();
           let room = usize::from(area.width.saturating_sub(1));
           let said = format!("{} samples", self.drawn);
           buf.set_stringn(area.x + 1, area.y, said, room, Style::default());
           let below = area.y + 1;
           buf.set_stringn(area.x + 1, below, bars, room, Style::default());
       }

       /// Whether it has more to show than it drew: the loop, woken, draws
       /// the panes that say so.
       fn stale(&self) -> bool {
           self.samples.taken.load(Ordering::Relaxed) != self.drawn
       }
   }

The application hands the runner its waker, and the runner sets what
waking does (wake its loop):

.. from: crates/i3tui-app/examples/tutorial-5.rs

.. code-block:: rust

   /// The runner tells the waker what waking does: wake its loop.
   fn waker(&self) -> Option<Waker> {
       Some(self.waker.clone())
   }

For rows read from a service, ``i3tui_data::source::Feed`` does this
work on tokio: it reads a ``Source`` in the background, keeps its rows,
and slows down while its pane is not seen.

Step 6: commands
----------------

.. image:: ../img/tutorial-6.svg
   :alt: Step 6: ': set 42' in the counter goes to Counter::run;
         ': greet Ada' on the command line is one of
         the application's commands, comes back as Effect::Host, and
         Tutorial::event puts a notice over the bar.

A pane may have **commands of its own**: the command line (``:``)
offers and runs them while the pane has the focus, beside i3tui's and the
application's; ``:pane-cmdline`` opens the pane's own box, which offers
only them and completes their arguments.

.. from: crates/i3tui-app/examples/tutorial-6.rs#pane-commands

.. code-block:: rust

   /// Its own commands: the command line offers them while its pane has
   /// the focus.
   fn commands(&self) -> Vec<(String, String)> {
       vec![
           ("set <n>".to_owned(), "set the count".to_owned()),
           ("reset".to_owned(), "back to zero".to_owned()),
       ]
   }

   /// Runs a line typed in that box.
   fn run(&mut self, line: &str, pane: &mut PaneCtx<'_>) -> Outcome {
       let mut words = line.split_whitespace();
       match (words.next(), words.next().map(str::parse::<i64>)) {
           (Some("set"), Some(Ok(count))) => self.count = count,
           (Some("set"), _) => pane.say("set takes a number"),
           (Some("reset"), None) => self.count = 0,
           _ => return Outcome::Ignored,
       }
       Outcome::Handled
   }

The **application's** commands are typed on the global command line,
``$mod+o :``, beside i3tui's own (``q``, ``split v``, ``open people``).
The registry names them, and i3tui hands a line back as
``Effect::Host``:

.. from: crates/i3tui-app/examples/tutorial-6.rs

.. code-block:: rust

   /// The application's own commands, typed on the global command line:
   /// i3tui hands them back as `Effect::Host`.
   fn commands(&self) -> Vec<String> {
       vec!["greet".to_owned()]
   }

.. from: crates/i3tui-app/examples/tutorial-6.rs#host-command

.. code-block:: rust

   // A command of its own, as typed: `greet Ada`.
   Effect::Host(line) => {
       if let Some(name) = line.strip_prefix("greet") {
           self.said = Some(format!("Hello, {}!", name.trim()));
       }
   }

``notice`` is what the application says over the bar's last line.

Step 7: workspaces, tabs, and the session
-----------------------------------------

.. image:: ../img/tutorial-7.svg
   :alt: Step 7: workspace 2 holds Notes and Hello as tabs. As it ends,
         Tutorial::save writes Manager::state, with Counter::save's
         count, to a file; as it starts, State::from_json and
         Manager::restore make the counter again by Parts::create.

A second **workspace** (``$mod+2``, back with ``$mod+1``) holds two
panes as **tabs** (``layout tabbed``). i3tui keeps the layout; a
component keeps its own state with ``save``:

.. from: crates/i3tui-app/examples/tutorial-7.rs#save

.. code-block:: rust

   /// What it keeps: the layout is i3tui's to keep, the count its own.
   fn save(&self) -> serde_json::Value {
       serde_json::json!({ "count": self.count })
   }

and is made again from it when the session is restored:

.. from: crates/i3tui-app/examples/tutorial-7.rs#restore

.. code-block:: rust

   // Made again from what it saved, when the session is restored.
   "counter" => {
       let count = saved
           .and_then(|saved| saved.get("count")?.as_i64())
           .unwrap_or(0);
       return Some(Box::new(Counter { count }));
   }

The application writes the session as it ends, however it ends:

.. from: crates/i3tui-app/examples/tutorial-7.rs#session

.. code-block:: rust

   /// Writes the session as it ends: every workspace, its panes and
   /// what each pane saved.
   fn save(&mut self) {
       if let Some(text) = self.manager.state().to_json() {
           let _ = std::fs::write(session(), text);
       }
   }

and reads it as it starts, making the layout afresh when there is
none:

.. from: crates/i3tui-app/examples/tutorial-7.rs#main

.. code-block:: rust

   fn main() {
       let samples = Arc::new(Samples::default());
       let waker = Waker::default();
       sample(Arc::clone(&samples), waker.clone());
       let parts = Box::new(Parts { samples });
       let mut app = Tutorial {
           manager: Manager::new(Config::default(), parts),
           exiting: false,
           waker,
           said: None,
       };
       // The last session, if there is one; else the layout made afresh.
       let restored = std::fs::read_to_string(session())
           .ok()
           .and_then(|text| i3tui_tiles::State::from_json(&text).ok())
           .is_some_and(|state| app.manager.restore(state).is_ok());
       if !restored {
           for command in [
               "open live",
               "open counter",
               "split v",
               "open people",
               // A second workspace, its two panes as tabs.
               "workspace 2",
               "open notes",
               "open hello",
               "layout tabbed",
               "workspace 1",
           ] {
               let _ = app.manager.command(command);
           }
       }
       if let Err(why) = i3tui_app::run(&mut app) {
           eprintln!("{why:?}");
       }
   }

Quit, run it again: the panes, the tabs and the count come back.

Step 8: the theme
-----------------

.. image:: ../img/tutorial-8.svg
   :alt: Step 8: 'theme light' comes back as Effect::Host; Theme::named
         gives the palette; set_theme recolours the bar and borders, and
         the shared theme the panes, which read it as they draw.

Panes draw in the **theme's** colours (``text``, ``title``, ``ok``,
``danger``, ``series`` …), never fixed ones, so the palettes (``tron``,
``amber``, ``mono``, ``light``) all read. Each role's type says which
side of a cell it goes on: ``Fg`` for text, ``Stroke`` for lines, ``Bg``
for grounds. ``Style::from`` puts it there, and a ground won't compile
as text. The application and its panes share one theme:

.. from: crates/i3tui-app/examples/tutorial-8.rs#theme

.. code-block:: rust

   /// The theme the panes draw in, shared by them and the application.
   type Shared = Rc<Cell<Theme>>;

   /// Text in the theme: its colour, on no ground of its own.
   fn text(theme: &Shared) -> Style {
       Style::from(theme.get().text)
   }

.. from: crates/i3tui-app/examples/tutorial-8.rs#themed

.. code-block:: rust

   // The theme's colours, never fixed ones: a palette switched
   // shows at the next frame.
   let theme = self.theme.get();
   let heading = Style::from(theme.title).add_modifier(Modifier::BOLD);
   buf.set_stringn(area.x + 1, area.y, "count", room, heading);
   let value = Style::from(if self.count < 0 {
       theme.danger
   } else {
       theme.ok
   });
   let count = self.count.to_string();
   let after = room.saturating_sub(6);
   buf.set_stringn(area.x + 7, area.y, count, after, value);

``theme light`` sets both: the manager's, for the chrome, and the
shared one, for the panes, at the next frame.

.. from: crates/i3tui-app/examples/tutorial-8.rs#theme-command

.. code-block:: rust

   // `theme light`: the manager's chrome and the panes alike.
   Effect::Host(line) if line.starts_with("theme") => {
       let name = line.trim_start_matches("theme").trim();
       match Theme::named(name) {
           Some(theme) => {
               self.manager.set_theme(theme);
               self.theme.set(theme);
               self.said = Some(format!("theme {name}"));
           }
           None => self.said = Some(format!("no theme {name}")),
       }
   }

The table needs nothing of its own: its ``ComponentPane`` is handed
the theme tiling draws in, and the switch reaches it with the rest.
