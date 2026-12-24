// SPDX-License-Identifier: GPL-3.0-or-later
//! A game that teaches an app's keys: each lesson lights up a part of the
//! screen, a row, a tab, a button, a field, and shows the keys that get
//! there. Only when the focus gets there does the next lesson come.
//!
//! With an [`Intent`](crate::Intent) it teaches what you do most: the
//! ways on from where the focus is that the model has seen most, each
//! with the keys that most often took it there. The app's own lessons
//! fill in where the model has seen too little.

use std::sync::{Arc, Mutex, MutexGuard};

use i3tui_kernel::{Kernel, ViewId};
use ratatui_core::buffer::Buffer;
use ratatui_core::layout::Rect;
use ratatui_core::style::{Color, Modifier};

/// How often a way must have been taken to be taught.
const SEEN: u32 = 2;

/// The most lessons the model gives in one game.
const LEARNT: usize = 5;

/// One lesson: where to get to, the keys that get there, and what it
/// says about them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lesson {
    /// The part to get to: an id, a key, or a piece of a path such as
    /// `Tabs` or `DataTable#list`.
    pub target: String,
    /// The keys, in order, as they're shown: `Ctrl-w l`.
    pub keys: String,
    /// What the lesson says.
    pub says: String,
}

impl Lesson {
    /// A lesson to get to `target` with `keys`.
    #[must_use]
    pub fn new(target: &str, keys: &str, says: &str) -> Self {
        Self {
            target: target.to_owned(),
            keys: keys.to_owned(),
            says: says.to_owned(),
        }
    }
}

/// Where the game is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// How many lessons were done before this one.
    pub done: usize,
    /// How many of the app's own lessons there are left, this one too
    /// if it's one.
    pub left: usize,
    /// The lesson.
    pub lesson: Lesson,
    /// It's one the model gave: a way you often take.
    pub learnt: bool,
}

type OnStep = Arc<dyn Fn(Option<&Step>) + Send + Sync>;

struct Inner {
    lessons: Vec<Lesson>,
    /// What teaches the ways taken most.
    intent: Option<crate::Intent>,
    /// The lesson being played, none when it isn't.
    now: Option<Step>,
    /// Started, waiting for a frame to pick the first lesson.
    starting: bool,
    /// The next of the app's lessons.
    next: usize,
    /// Lessons the model gave this game.
    learnt: usize,
    colour: Color,
    on_step: Vec<OnStep>,
    /// The step last told, so each is told once, and whether any was.
    told: Option<Step>,
    told_any: bool,
}

/// The game, shared between the app, which plays it, and whoever starts
/// it and shows its lesson. Cheap to clone.
#[derive(Clone)]
pub struct Tutor {
    inner: Arc<Mutex<Inner>>,
}

impl std::fmt::Debug for Tutor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner = self.lock();
        f.debug_struct("Tutor")
            .field("lessons", &inner.lessons.len())
            .field("now", &inner.now)
            .finish_non_exhaustive()
    }
}

impl Tutor {
    /// A game of the app's own `lessons`, not started.
    #[must_use]
    pub fn new(lessons: Vec<Lesson>) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                lessons,
                intent: None,
                now: None,
                starting: false,
                next: 0,
                learnt: 0,
                colour: Color::Magenta,
                on_step: Vec::new(),
                told: None,
                told_any: false,
            })),
        }
    }

    /// Teaches first the ways `intent` has seen taken most from where
    /// the focus is, with the keys that took them.
    #[must_use]
    pub fn learning_from(self, intent: crate::Intent) -> Self {
        self.lock().intent = Some(intent);
        self
    }

    /// The ground the part to get to is lit with. Magenta by default.
    #[must_use]
    pub fn colour(self, colour: Color) -> Self {
        self.lock().colour = colour;
        self
    }

    /// Calls `f` with each new step, and with none when the game ends,
    /// all done or stopped.
    #[must_use]
    pub fn on_step(self, f: impl Fn(Option<&Step>) + Send + Sync + 'static) -> Self {
        self.lock().on_step.push(Arc::new(f));
        self
    }

    /// Starts again from the first lesson, on the next frame.
    pub fn start(&self) {
        let mut inner = self.lock();
        inner.next = 0;
        inner.learnt = 0;
        inner.now = None;
        inner.starting = true;
    }

    /// Ends it.
    pub fn stop(&self) {
        let mut inner = self.lock();
        inner.now = None;
        inner.starting = false;
    }

    /// Whether it's being played.
    #[must_use]
    pub fn playing(&self) -> bool {
        let inner = self.lock();
        inner.now.is_some() || inner.starting
    }

    /// Skips the lesson being played, on the next frame.
    pub fn skip(&self) {
        let mut inner = self.lock();
        if inner.now.take().is_some() {
            inner.starting = true;
        }
    }

    /// The step being played.
    #[must_use]
    pub fn step(&self) -> Option<Step> {
        self.lock().now.clone()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// After a frame: on to the next lesson once the focus is where this
    /// one leads, and tells whoever asked of a new step.
    pub(crate) fn after_frame(&self, kernel: &Kernel, view: ViewId) {
        let (step, calls) = {
            let mut inner = self.lock();
            let reached = inner
                .now
                .as_ref()
                .is_some_and(|s| kernel.focus_in(view, &s.lesson.target));
            if reached || inner.starting {
                let done = inner.now.as_ref().map_or(0, |s| s.done + 1);
                let from = inner.now.take().map(|s| s.lesson.target);
                inner.starting = false;
                inner.now = inner.pick(kernel, view, done, from.as_deref());
            }
            if inner.told_any && inner.told == inner.now {
                return;
            }
            inner.told_any = true;
            let Inner { told, now, .. } = &mut *inner;
            told.clone_from(now);
            (inner.now.clone(), inner.on_step.clone())
        };
        for f in calls {
            f(step.as_ref());
        }
    }

    /// Lights up where the lesson leads, when it's drawn.
    pub(crate) fn paint(&self, buf: &mut Buffer, kernel: &Kernel) {
        let inner = self.lock();
        let Some(step) = &inner.now else {
            return;
        };
        if let Some(rect) = kernel.rect_of_target(&step.lesson.target) {
            light(buf, rect, inner.colour);
        }
    }
}

impl Inner {
    /// The next lesson: the way most taken on from here that's on
    /// screen, else the app's next one; none when they're all done.
    fn pick(
        &mut self,
        kernel: &Kernel,
        view: ViewId,
        done: usize,
        last: Option<&str>,
    ) -> Option<Step> {
        let here = kernel.focused_component(view).map(|c| c.path);
        if self.learnt < LEARNT
            && let (Some(intent), Some(here)) = (&self.intent, &here)
            && let Some((to, keys, seen)) =
                intent.ways_from(here).into_iter().find(|(to, _, seen)| {
                    *seen >= SEEN
                        && to != here
                        && Some(to.as_str()) != last
                        && kernel.rect_of_target(to).is_some()
                })
        {
            self.learnt += 1;
            return Some(Step {
                done,
                left: self.lessons.len() - self.next,
                lesson: Lesson::new(
                    &to,
                    &keys,
                    &format!("you often go here next ({seen} times)"),
                ),
                learnt: true,
            });
        }
        let lesson = self.lessons.get(self.next)?.clone();
        let left = self.lessons.len() - self.next;
        self.next += 1;
        Some(Step {
            done,
            left,
            lesson,
            learnt: false,
        })
    }
}

/// Lights `rect`: its edge cells on `colour`, bold, so what's inside
/// still reads; a rect one row tall is lit whole.
fn light(buf: &mut Buffer, rect: Rect, colour: Color) {
    let rect = rect.intersection(buf.area);
    if rect.is_empty() {
        return;
    }
    for y in rect.top()..rect.bottom() {
        for x in rect.left()..rect.right() {
            let Some(cell) = buf.cell_mut((x, y)) else {
                continue;
            };
            let edge = x == rect.left()
                || x + 1 == rect.right()
                || y == rect.top()
                || y + 1 == rect.bottom();
            if edge || rect.height == 1 {
                cell.bg = colour;
                cell.modifier.insert(Modifier::BOLD);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use i3tui_kernel::testing::TestApp;
    use i3tui_kernel::{Element, KeyCode, Stack, Text};

    fn got<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
        m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn two() -> TestApp {
        let root = Element::from(
            Stack::new()
                .child(Element::from(Text::new("a")).focusable(true).key("one"))
                .child(Element::from(Text::new("b")).focusable(true).key("two")),
        );
        let mut t = TestApp::new(root).size(10, 2);
        t.frame();
        t
    }

    fn play(t: &mut TestApp, tutor: &Tutor, key: Option<KeyCode>) {
        if let Some(key) = key {
            t.press(key);
        }
        t.frame();
        let view = t.view();
        t.with(|k| tutor.after_frame(k, view));
    }

    #[test]
    fn it_goes_on_only_where_the_lesson_leads() {
        let mut t = two();
        let told = Arc::new(Mutex::new(Vec::new()));
        let heard = Arc::clone(&told);
        let tutor = Tutor::new(vec![
            Lesson::new("two", "Tab Tab", "Tab moves on"),
            Lesson::new("one", "Tab", "and round again"),
        ])
        .on_step(move |step| got(&heard).push(step.map(|s| s.done)));
        tutor.start();
        play(&mut t, &tutor, None);
        assert!(t.kernel().rect_of_target("two").is_some());
        play(&mut t, &tutor, Some(KeyCode::Tab));
        assert_eq!(tutor.step().map(|s| s.done), Some(0), "not there yet");
        play(&mut t, &tutor, Some(KeyCode::Tab));
        assert_eq!(tutor.step().map(|s| s.done), Some(1), "there: the next");
        play(&mut t, &tutor, Some(KeyCode::Tab));
        assert!(!tutor.playing(), "all done");
        assert_eq!(*got(&told), [Some(0), Some(1), None]);
    }

    #[test]
    fn the_model_teaches_the_way_most_taken() {
        use i3tui_intent::{Component, Model};
        let mut t = two();
        let at = |t: &TestApp| {
            t.kernel()
                .focused_component(t.view())
                .map_or_else(|| panic!("a focus"), |c| c.path)
        };
        t.press(KeyCode::Tab);
        t.frame();
        let one = at(&t);
        t.press(KeyCode::Tab);
        t.frame();
        let two = at(&t);
        assert_ne!(one, two);
        let intent = crate::Intent::new(Model::empty());
        let key = |c| i3tui_kernel::KeyEvent::new(c, i3tui_kernel::Mods::NONE);
        for _ in 0..3 {
            intent.focus(Component::new("Text").path(one.clone()));
            intent.typed(&key(KeyCode::Char('j')));
            intent.focus(Component::new("Text").path(two.clone()));
        }
        assert_eq!(intent.ways_from(&one), [(two.clone(), "j".to_owned(), 3)]);
        let tutor =
            Tutor::new(vec![Lesson::new("one", "Tab", "the app's own")]).learning_from(intent);
        // Back on `one`: the way most taken from there comes first.
        t.press(KeyCode::Tab);
        tutor.start();
        play(&mut t, &tutor, None);
        assert_eq!(at(&t), one);
        let step = tutor.step().unwrap_or_else(|| panic!("a lesson"));
        assert!(step.learnt, "{step:?}");
        assert_eq!(
            (step.lesson.target.as_str(), step.lesson.keys.as_str()),
            (two.as_str(), "j")
        );
        // Got there, the app's own lesson is next.
        play(&mut t, &tutor, Some(KeyCode::Tab));
        let step = tutor.step().unwrap_or_else(|| panic!("the app's lesson"));
        assert!(!step.learnt);
        assert_eq!(step.lesson.target, "one");
    }
}
