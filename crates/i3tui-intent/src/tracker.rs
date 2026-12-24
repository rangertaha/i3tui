//! The model as an app runs: told each time the focus moves, it learns
//! the move and guesses the next.

use std::collections::HashMap;

use crate::{Belief, Component, Level, Model, Recorder};

/// What the tracker thinks the focus will go to next.
#[derive(Clone, Debug, PartialEq)]
pub struct Guess {
    /// The component, with its path when it's been seen before.
    pub component: Component,
    /// The level the guess was made at: the finest one that knew enough.
    pub level: Level,
    /// How likely it is, 0 to 1.
    pub chance: f64,
    /// What the person seems to mean to do, and how sure, once the model
    /// is trained.
    pub intent: Option<(String, f64)>,
    /// The component's shortcut keys and what each does, when the app
    /// knows them: what to show as the next keys.
    pub keys: Vec<(String, String)>,
}

/// Whether `outer` is `inner` or holds it, by their paths.
fn holds(outer: &Component, inner: &Component) -> bool {
    !outer.path.is_empty()
        && (inner.path == outer.path || inner.path.starts_with(&format!("{}/", outer.path)))
}

/// Learns each focus move as it happens and guesses the next.
#[derive(Debug)]
pub struct Tracker {
    model: Model,
    belief: Option<Belief>,
    last: Option<Component>,
    /// Each component last seen, by its name at each level.
    seen: HashMap<(Level, String), Component>,
    /// Whether moves are added to the model.
    learn: bool,
    /// How many moves out of a component a level needs before it's
    /// trusted to guess.
    enough: f64,
    recorder: Option<Recorder>,
    moves: usize,
}

impl Tracker {
    /// A tracker starting from `model`, learning as it goes.
    #[must_use]
    pub fn new(model: Model) -> Self {
        let belief = model.hmm.as_ref().map(crate::Hmm::belief);
        Self {
            model,
            belief,
            last: None,
            seen: HashMap::new(),
            learn: true,
            enough: 3.0,
            recorder: None,
            moves: 0,
        }
    }

    /// Whether moves are added to the model; on by default.
    #[must_use]
    pub const fn learning(mut self, learn: bool) -> Self {
        self.learn = learn;
        self
    }

    /// Writing each move to `recorder` too, to train on later.
    #[must_use]
    pub fn recording(mut self, recorder: Recorder) -> Self {
        self.recorder = Some(recorder);
        self
    }

    /// The model, as learnt so far.
    #[must_use]
    pub const fn model(&self) -> &Model {
        &self.model
    }

    /// The component the focus is on, if it's been told.
    #[must_use]
    pub const fn current(&self) -> Option<&Component> {
        self.last.as_ref()
    }

    /// How many moves it's been told of.
    #[must_use]
    pub const fn moves(&self) -> usize {
        self.moves
    }

    /// The focus is on `now`. Whether that's a move: the same component
    /// again isn't.
    pub fn focus(&mut self, now: Component) -> bool {
        if self.last.as_ref().is_some_and(|last| {
            last.path == now.path && last.kind == now.kind && last.key == now.key
        }) {
            return false;
        }
        if let Some(last) = &self.last
            && self.learn
        {
            self.model.observe(last, &now);
        }
        if let (Some(belief), Some(hmm)) = (&mut self.belief, &self.model.hmm) {
            belief.saw(hmm, &now.name(self.model.hmm_level));
        }
        if let Some(recorder) = &mut self.recorder {
            recorder.write(&now);
        }
        for level in Level::FINEST_FIRST {
            self.seen.insert((level, now.name(level)), now.clone());
        }
        self.last = Some(now);
        self.moves += 1;
        true
    }

    /// Its guess at the next component, from the finest level that has
    /// seen enough moves out of this one, blended with what the hidden
    /// Markov model expects. `None` before the first move, or when
    /// nothing has been seen to follow.
    #[must_use]
    pub fn guess(&self) -> Option<Guess> {
        let last = self.last.as_ref()?;
        let hmm_next: Option<HashMap<&str, f64>> = match (&self.belief, &self.model.hmm) {
            (Some(belief), Some(hmm)) => Some(belief.next(hmm).into_iter().collect()),
            _ => None,
        };
        let intent = match (&self.belief, &self.model.hmm) {
            (Some(belief), Some(hmm)) => belief.intent(hmm).map(|(name, p)| (name.to_owned(), p)),
            _ => None,
        };
        for level in Level::FINEST_FIRST {
            let matrix = self.model.matrix(level);
            let from = last.name(level);
            if matrix.seen(&from) < self.enough {
                continue;
            }
            let here = last.name(level);
            let best = matrix
                .next(&from, 16)
                .into_iter()
                .filter(|(name, _)| *name != here)
                .map(|(name, p)| (self.component(level, name), p))
                // Not what holds the focus now: it's already there.
                .filter(|(c, _)| !holds(c, last))
                .map(|(component, p)| {
                    let p = match &hmm_next {
                        Some(next) => {
                            let h = next
                                .get(component.name(self.model.hmm_level).as_str())
                                .copied()
                                .unwrap_or(0.0);
                            0.6 * p + 0.4 * h
                        }
                        None => p,
                    };
                    (component, p)
                })
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((component, chance)) = best {
                return Some(Guess {
                    component,
                    level,
                    chance,
                    intent,
                    keys: Vec::new(),
                });
            }
        }
        None
    }

    /// The likeliest way on from here, up to `steps` long: the guess, then
    /// from each step the likeliest next that isn't on the way already,
    /// each with the chance of getting that far. Empty with no guess.
    #[must_use]
    pub fn path(&self, steps: usize) -> Vec<(Component, f64)> {
        let Some(first) = self.guess() else {
            return Vec::new();
        };
        let level = first.level;
        let matrix = self.model.matrix(level);
        let mut been: Vec<String> = self
            .last
            .iter()
            .map(|c| c.name(level))
            .chain([first.component.name(level)])
            .collect();
        let mut chance = first.chance;
        let mut path = vec![(first.component, chance)];
        while path.len() < steps {
            let from = been.last().cloned().unwrap_or_default();
            if matrix.seen(&from) <= 0.0 {
                break;
            }
            let Some((name, p)) = matrix
                .next(&from, 16)
                .into_iter()
                .find(|(name, _)| !been.iter().any(|b| b == name))
            else {
                break;
            };
            chance *= p;
            let name = name.to_owned();
            path.push((self.component(level, &name), chance));
            been.push(name);
        }
        path
    }

    /// The component named `name` at `level`: as last seen, or made from
    /// its name when it hasn't been.
    fn component(&self, level: Level, name: &str) -> Component {
        if let Some(seen) = self.seen.get(&(level, name.to_owned())) {
            return seen.clone();
        }
        let (kind, rest) = match level {
            Level::Kind => (name, None),
            Level::Id => name
                .split_once('@')
                .map_or((name, None), |(k, i)| (k, Some(i))),
            Level::Key => name
                .split_once('#')
                .map_or((name, None), |(k, i)| (k, Some(i))),
        };
        let mut c = Component::new(kind);
        match (level, rest) {
            (Level::Id, Some(id)) => c.id = Some(id.to_owned()),
            (Level::Key, Some(key)) => c.key = Some(key.to_owned()),
            _ => {}
        }
        c
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    fn list() -> Component {
        Component::new("DataTable")
            .id("articles")
            .key("list")
            .path("root/DataTable#list")
    }

    fn reader() -> Component {
        Component::new("Drawer")
            .id("reader")
            .key("reader")
            .path("root/Drawer#reader")
    }

    #[test]
    fn starts_from_the_initial_matrix() {
        let mut t = Tracker::new(Model::initial());
        assert!(t.guess().is_none());
        t.focus(Component::new("DataTable").path("root/DataTable"));
        let g = t.guess().expect("the initial matrix knows tables");
        assert_eq!(g.level, Level::Kind);
        assert_eq!(g.component.kind, "Drawer");
        assert_eq!(g.component.path.len(), 0, "never seen, so no path");
    }

    #[test]
    fn learns_by_key_and_knows_where_it_is() {
        let mut t = Tracker::new(Model::empty());
        for _ in 0..5 {
            assert!(t.focus(list()));
            assert!(t.focus(reader()));
        }
        assert!(!t.focus(reader()), "the same component isn't a move");
        let g = t.guess().expect("a guess");
        assert_eq!(g.level, Level::Key);
        assert_eq!(g.component, list());
        assert!(g.chance > 0.5, "{g:?}");
        assert_eq!(t.moves(), 10);
    }

    #[test]
    fn walks_the_likeliest_way_on_without_going_round() {
        let a = Component::new("A").key("a").path("root/A#a");
        let b = Component::new("B").key("b").path("root/B#b");
        let c = Component::new("C").key("c").path("root/C#c");
        let mut t = Tracker::new(Model::empty());
        for _ in 0..6 {
            t.focus(a.clone());
            t.focus(b.clone());
            t.focus(c.clone());
        }
        t.focus(a.clone());
        let path = t.path(5);
        let names: Vec<String> = path.iter().map(|(c, _)| c.name(Level::Key)).collect();
        assert_eq!(names, ["B#b", "C#c"], "stops before coming back to A");
        assert!(path[1].1 <= path[0].1, "chance only falls along it");
    }

    #[test]
    fn never_guesses_what_holds_the_focus() {
        let drawer = Component::new("Drawer").key("d").path("root/Drawer#d");
        let reader = Component::new("Markdown")
            .key("r")
            .path("root/Drawer#d/Markdown#r");
        let mut t = Tracker::new(Model::empty());
        for _ in 0..6 {
            t.focus(list());
            t.focus(drawer.clone());
            t.focus(reader.clone());
        }
        let g = t.guess().expect("a guess");
        assert_ne!(g.component, drawer, "the drawer holds the reader");
        assert_eq!(g.component, list());
    }

    #[test]
    fn not_learning_leaves_the_model() {
        let mut t = Tracker::new(Model::empty()).learning(false);
        t.focus(list());
        t.focus(reader());
        assert_eq!(t.model().keys.states.len(), 0);
    }

    #[test]
    fn the_hmm_takes_part() {
        let mut m = Model::empty();
        let run: Vec<Component> = (0..10).flat_map(|_| [list(), reader()]).collect();
        m.train(&[run], Level::Key, 2, 30, |_| {});
        let mut t = Tracker::new(m);
        t.focus(list());
        let g = t.guess().expect("a guess");
        // Not seen by this tracker yet, so known by its key alone.
        assert_eq!(g.component.kind, "Drawer");
        assert_eq!(g.component.key.as_deref(), Some("reader"));
        assert!(g.intent.is_some());
    }
}
