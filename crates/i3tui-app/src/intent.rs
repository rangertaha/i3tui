//! Where the focus will go next, learnt as the app runs and shown on
//! screen: see [`i3tui_intent`].

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use i3tui_intent::{Component, Guess, Model, Recorder, Tracker};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::Color;

/// Learns how a person moves between components and guesses where they'll
/// go next, painting that component so it stands out.
///
/// Give it to [`crate::App::builder`]'s `intent` and keep a clone to read
/// [`Self::guess`] from. Every clone is the same tracker.
///
/// ```no_run
/// use i3tui_app::Intent;
/// use i3tui_intent::Model;
///
/// let intent = Intent::new(Model::initial())
///     .model_file("/home/me/.config/myapp/models/intent.json")
///     .standout(true);
/// ```
#[derive(Clone, Debug)]
pub struct Intent {
    inner: Arc<Mutex<Inner>>,
}

/// What's told each time the guess changes.
type OnGuess = Arc<dyn Fn(&Guess) + Send + Sync>;

struct Inner {
    tracker: Tracker,
    /// Where the model is saved as it learns, and as the app ends.
    file: Option<PathBuf>,
    /// Paint the guess so it stands out.
    standout: bool,
    /// The ground it's painted with.
    colour: Color,
    /// The least chance that's painted.
    at_least: f64,
    /// Moves since the model was last saved.
    unsaved: usize,
    /// Told each time the guess changes.
    on_guess: Vec<OnGuess>,
    /// The guess last told, by its path and name.
    told: Option<(String, String)>,
    /// Each guessed component's keys, by path, as the kernel last gave.
    keys: std::collections::HashMap<String, Vec<(String, String)>>,
    /// The focus is to go to the guess on the next frame.
    go: bool,
    /// The paths the focus was on, oldest first, the last where it is.
    history: Vec<String>,
    /// The focus is to go back one, on the next frame.
    back: bool,
    /// The keys typed since the focus last moved, spelled out.
    typed: Vec<String>,
    /// How the focus got from one place to another: by the pair of
    /// paths, each run of keys that did it and how often.
    ways: std::collections::HashMap<(String, String), std::collections::HashMap<String, u32>>,
}

/// The most keys kept as the way from one place to another.
const WAY_KEYS: usize = 6;

/// The most steps back kept.
const HISTORY: usize = 64;

impl std::fmt::Debug for Inner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inner")
            .field("tracker", &self.tracker)
            .field("file", &self.file)
            .field("standout", &self.standout)
            .field("on_guess", &self.on_guess.len())
            .field("go", &self.go)
            .finish_non_exhaustive()
    }
}

/// Moves between saves of the model.
const SAVE_EVERY: usize = 50;

impl Intent {
    /// Learning from `model` on: [`Model::initial`], or one loaded with
    /// [`Model::load_or`].
    #[must_use]
    pub fn new(model: Model) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                tracker: Tracker::new(model),
                file: None,
                standout: false,
                colour: Color::Indexed(236),
                at_least: 0.35,
                unsaved: 0,
                on_guess: Vec::new(),
                told: None,
                keys: std::collections::HashMap::new(),
                go: false,
                history: Vec::new(),
                back: false,
                typed: Vec::new(),
                ways: std::collections::HashMap::new(),
            })),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Saving the model to `path` as it learns and as the app ends.
    #[must_use]
    pub fn model_file(self, path: impl Into<PathBuf>) -> Self {
        self.lock().file = Some(path.into());
        self
    }

    /// Writing every move to `recorder` too, to train on: see
    /// [`Recorder::open`].
    #[must_use]
    pub fn recording(self, recorder: Recorder) -> Self {
        {
            let mut inner = self.lock();
            let tracker = std::mem::replace(&mut inner.tracker, Tracker::new(Model::empty()));
            inner.tracker = tracker.recording(recorder);
        }
        self
    }

    /// Whether moves are added to the model; on by default.
    #[must_use]
    pub fn learning(self, learn: bool) -> Self {
        {
            let mut inner = self.lock();
            let tracker = std::mem::replace(&mut inner.tracker, Tracker::new(Model::empty()));
            inner.tracker = tracker.learning(learn);
        }
        self
    }

    /// Whether the guess is painted so it stands out; off by default.
    #[must_use]
    pub fn standout(self, on: bool) -> Self {
        self.set_standout(on);
        self
    }

    /// Turns the painting of the guess on or off as the app runs.
    pub fn set_standout(&self, on: bool) {
        self.lock().standout = on;
    }

    /// Whether the guess is painted.
    #[must_use]
    pub fn standing_out(&self) -> bool {
        self.lock().standout
    }

    /// The ground the guess is painted with; a dark grey by default.
    #[must_use]
    pub fn colour(self, colour: Color) -> Self {
        self.lock().colour = colour;
        self
    }

    /// The least chance that's painted, 0 to 1; 0.35 by default.
    #[must_use]
    pub fn at_least(self, chance: f64) -> Self {
        self.lock().at_least = chance.clamp(0.0, 1.0);
        self
    }

    /// Calls `f` each time the component guessed changes (not its chance),
    /// after the frame it changed
    /// in: to load, cache or free what the next component needs before
    /// the person gets there.
    #[must_use]
    pub fn on_guess(self, f: impl Fn(&Guess) + Send + Sync + 'static) -> Self {
        self.lock().on_guess.push(Arc::new(f));
        self
    }

    /// Where it thinks the focus will go next, with that component's keys
    /// once it's been drawn.
    #[must_use]
    pub fn guess(&self) -> Option<Guess> {
        let inner = self.lock();
        let mut guess = inner.tracker.guess()?;
        if let Some(keys) = inner.keys.get(&guess.component.path) {
            guess.keys.clone_from(keys);
        }
        Some(guess)
    }

    /// The likeliest way on from here, up to `steps` components long,
    /// each with the chance of getting that far: what to show as a path
    /// of where the person is heading.
    #[must_use]
    pub fn path(&self, steps: usize) -> Vec<(i3tui_intent::Component, f64)> {
        self.lock().tracker.path(steps)
    }

    /// Moves the focus to the guess, on the next frame; nothing when
    /// there's no guess or it isn't on screen.
    pub fn focus_next(&self) {
        self.lock().go = true;
    }

    /// Moves the focus back to where it was before, on the next frame:
    /// a step back along the way it came, the way [`Self::focus_next`]
    /// is a step on along the way it's guessed to go.
    pub fn focus_back(&self) {
        self.lock().back = true;
    }

    /// How many steps back there are.
    #[must_use]
    pub fn steps_back(&self) -> usize {
        self.lock().history.len().saturating_sub(1)
    }

    /// The ways on from `from`, likeliest first: where each goes, the
    /// keys that most often took it there, and how often they did.
    #[must_use]
    pub fn ways_from(&self, from: &str) -> Vec<(String, String, u32)> {
        let inner = self.lock();
        let mut ways: Vec<(String, String, u32)> = inner
            .ways
            .iter()
            .filter(|((was, _), _)| was == from)
            .filter_map(|((_, to), runs)| {
                let total = runs.values().sum();
                let (keys, _) = runs
                    .iter()
                    .max_by_key(|(keys, n)| (**n, std::cmp::Reverse((*keys).clone())))?;
                Some((to.clone(), keys.clone(), total))
            })
            .collect();
        ways.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
        ways
    }

    /// A key that was typed, learnt as part of the way to wherever the
    /// focus goes next.
    pub(crate) fn typed(&self, key: &i3tui_kernel::KeyEvent) {
        let mut inner = self.lock();
        inner.typed.push(spell(key));
        if inner.typed.len() > WAY_KEYS {
            inner.typed.remove(0);
        }
    }

    /// The component the focus is on.
    #[must_use]
    pub fn current(&self) -> Option<Component> {
        self.lock().tracker.current().cloned()
    }

    /// The model as learnt so far.
    #[must_use]
    pub fn model(&self) -> Model {
        self.lock().tracker.model().clone()
    }

    /// The focus is on `now`, saving the model now and then.
    pub(crate) fn focus(&self, now: Component) {
        let mut inner = self.lock();
        if !now.path.is_empty() && inner.history.last() != Some(&now.path) {
            // The keys that brought it here, learnt as the way here from
            // where it was.
            let typed = std::mem::take(&mut inner.typed);
            if let Some(was) = inner.history.last().cloned()
                && !typed.is_empty()
            {
                *inner
                    .ways
                    .entry((was, now.path.clone()))
                    .or_default()
                    .entry(typed.join(" "))
                    .or_default() += 1;
            }
            // A step back lands where the history ends, so it isn't
            // another step.
            inner.history.push(now.path.clone());
            if inner.history.len() > HISTORY {
                inner.history.remove(0);
            }
        }
        if inner.tracker.focus(now) {
            inner.unsaved += 1;
            if inner.unsaved >= SAVE_EVERY {
                inner.save();
            }
        }
    }

    /// After a frame: learns the keys of the guess from `keys_at`, tells
    /// whoever asked if the guess changed, and gives the path to focus if
    /// [`Self::focus_next`] asked.
    pub(crate) fn after_frame(
        &self,
        keys_at: impl Fn(&str) -> Vec<(String, String)>,
    ) -> Option<String> {
        let (guess, calls, go) = {
            let mut inner = self.lock();
            if std::mem::take(&mut inner.back) && inner.history.len() > 1 {
                inner.history.pop();
                return inner.history.last().cloned();
            }
            let go = std::mem::take(&mut inner.go);
            let Some(mut guess) = inner.tracker.guess() else {
                inner.told = None;
                return None;
            };
            let path = guess.component.path.clone();
            if !path.is_empty() {
                let keys = keys_at(&path);
                inner.keys.insert(path.clone(), keys.clone());
                guess.keys = keys;
            }
            let told = (path, guess.component.name(guess.level));
            let calls = if inner.told.as_ref() == Some(&told) {
                Vec::new()
            } else {
                inner.told = Some(told);
                inner.on_guess.clone()
            };
            (guess, calls, go)
        };
        // Outside the lock, so a callback may ask for the guess again.
        for f in calls {
            f(&guess);
        }
        (go && !guess.component.path.is_empty()).then_some(guess.component.path)
    }

    /// Paints the guess over `buf`, if it's on, likely enough, somewhere
    /// else than the focus, and `rect_of` knows where it is.
    pub(crate) fn paint(&self, buf: &mut Buffer, rect_of: impl Fn(&str) -> Option<Rect>) {
        let inner = self.lock();
        if !inner.standout {
            return;
        }
        let Some(guess) = inner.tracker.guess() else {
            return;
        };
        if guess.chance < inner.at_least || guess.component.path.is_empty() {
            return;
        }
        if inner
            .tracker
            .current()
            .is_some_and(|c| c.path == guess.component.path)
        {
            return;
        }
        let Some(rect) = rect_of(&guess.component.path) else {
            return;
        };
        paint(buf, rect, inner.colour);
    }

    /// Saves the model, if it has a file.
    pub(crate) fn save(&self) {
        self.lock().save();
    }
}

impl Inner {
    fn save(&mut self) {
        self.unsaved = 0;
        if let Some(file) = &self.file {
            // A model that can't be saved is learnt again next run.
            let _ = self.tracker.model().save(file);
        }
    }
}

/// A key as it's shown: `Ctrl-w`, `Shift-Tab`, `Enter`, `j`.
pub(crate) fn spell(key: &i3tui_kernel::KeyEvent) -> String {
    use i3tui_kernel::{KeyCode, Mods};
    let name = match key.code {
        KeyCode::Char(' ') => "Space".to_owned(),
        KeyCode::Char(c) => c.to_string(),
        KeyCode::BackTab => "Shift-Tab".to_owned(),
        KeyCode::F(n) => format!("F{n}"),
        other => format!("{other:?}"),
    };
    let mut out = String::new();
    if key.mods.contains(Mods::CTRL) {
        out.push_str("Ctrl-");
    }
    if key.mods.contains(Mods::ALT) {
        out.push_str("Alt-");
    }
    // A letter's case already says Shift.
    if key.mods.contains(Mods::SHIFT) && !matches!(key.code, KeyCode::Char(_) | KeyCode::BackTab) {
        out.push_str("Shift-");
    }
    out + &name
}

/// Gives the cells in `rect` at the terminal's own ground `colour`.
fn paint(buf: &mut Buffer, rect: Rect, colour: Color) {
    let rect = rect.intersection(buf.area);
    for y in rect.top()..rect.bottom() {
        for x in rect.left()..rect.right() {
            if let Some(cell) = buf.cell_mut((x, y))
                && cell.bg == Color::Reset
            {
                cell.bg = colour;
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    fn list() -> Component {
        Component::new("DataTable").key("list").path("root/list")
    }

    fn reader() -> Component {
        Component::new("Drawer").key("reader").path("root/reader")
    }

    #[test]
    fn a_step_back_goes_where_the_focus_was() {
        let intent = Intent::new(Model::empty());
        let keys = |_: &str| Vec::new();
        intent.focus_back();
        assert_eq!(intent.after_frame(keys), None, "nowhere to go back to");
        intent.focus(list());
        intent.focus(reader());
        intent.focus(reader());
        assert_eq!(intent.steps_back(), 1, "the same place twice is one step");
        intent.focus_back();
        assert_eq!(intent.after_frame(keys).as_deref(), Some("root/list"));
        // Landing there is no new step.
        intent.focus(list());
        assert_eq!(intent.steps_back(), 0);
    }

    #[test]
    fn paints_the_guess_only() {
        let intent = Intent::new(Model::empty()).standout(true);
        for _ in 0..5 {
            intent.focus(list());
            intent.focus(reader());
        }
        let mut buf = Buffer::empty(Rect::new(0, 0, 4, 2));
        buf[(0, 1)].bg = Color::Red;
        intent.paint(&mut buf, |path| {
            (path == "root/list").then_some(Rect::new(0, 0, 4, 2))
        });
        assert_eq!(buf[(0, 0)].bg, Color::Indexed(236));
        assert_eq!(buf[(0, 1)].bg, Color::Red, "a ground of its own is kept");
        let mut off = Buffer::empty(Rect::new(0, 0, 4, 2));
        intent.set_standout(false);
        intent.paint(&mut off, |_| Some(Rect::new(0, 0, 4, 2)));
        assert_eq!(off[(0, 0)].bg, Color::Reset);
    }

    #[test]
    fn tells_when_the_guess_changes_and_gives_where_to_go() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let told = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&told);
        let intent = Intent::new(Model::empty()).on_guess(move |_| {
            count.fetch_add(1, Ordering::SeqCst);
        });
        for _ in 0..5 {
            intent.focus(list());
            intent.focus(reader());
        }
        let keys = |_: &str| vec![("e".to_owned(), "edit".to_owned())];
        assert_eq!(intent.after_frame(keys), None, "not asked to go");
        assert_eq!(intent.after_frame(keys), None);
        assert_eq!(told.load(Ordering::SeqCst), 1, "told once for one guess");
        let guess = intent.guess().expect("a guess");
        assert_eq!(guess.keys, [("e".to_owned(), "edit".to_owned())]);
        intent.focus_next();
        assert_eq!(intent.after_frame(keys).as_deref(), Some("root/list"));
        assert_eq!(intent.after_frame(keys), None, "asked once, goes once");
    }

    #[test]
    fn saves_as_it_learns() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("intent.json");
        let intent = Intent::new(Model::empty()).model_file(&file);
        for _ in 0..SAVE_EVERY {
            intent.focus(list());
            intent.focus(reader());
        }
        let saved = Model::load(&file).expect("saved");
        assert!(saved.keys.seen("DataTable#list") > 0.0);
    }
}
