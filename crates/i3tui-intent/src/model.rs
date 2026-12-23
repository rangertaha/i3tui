//! The three transition matrices, by type, id and key, and the hidden
//! Markov model over them, as one file.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Component, Hmm, Level, Matrix, Round};

/// The matrix every app starts with: how people move between i3tui's own
/// component types, before they've moved at all.
pub const INITIAL: &str = include_str!("initial.json");

/// What's known of how a person moves between components.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    /// Between types: `DataTable` to `Drawer`.
    pub kinds: Matrix,
    /// Between ids: `DataTable@articles` to `Drawer@reader`.
    pub ids: Matrix,
    /// Between keys: `DataTable#list` to `Tree#topics`.
    pub keys: Matrix,
    /// What the moves say a person means to do, once trained.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hmm: Option<Hmm>,
    /// The level the hidden Markov model was trained at.
    #[serde(default = "hmm_level_default")]
    pub hmm_level: Level,
}

const fn hmm_level_default() -> Level {
    Level::Key
}

/// An initial matrix as it's written by hand: at each level, from a
/// component's name to the names that follow it and how often.
type Written = BTreeMap<Level, BTreeMap<String, BTreeMap<String, f64>>>;

/// What went wrong reading or writing a model.
#[derive(Debug)]
pub enum Error {
    /// It couldn't be read or written.
    Io(std::path::PathBuf, std::io::Error),
    /// It isn't a model.
    Parse(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(path, e) => write!(f, "{}: {e}", path.display()),
            Self::Parse(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for Error {}

impl Default for Model {
    fn default() -> Self {
        Self::initial()
    }
}

impl Model {
    /// An empty model: nothing known.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            kinds: Matrix::new(),
            ids: Matrix::new(),
            keys: Matrix::new(),
            hmm: None,
            hmm_level: hmm_level_default(),
        }
    }

    /// The model with i3tui's initial matrix, [`INITIAL`].
    #[must_use]
    pub fn initial() -> Self {
        // It's checked by a test, so it always reads.
        Self::from_initial(INITIAL).unwrap_or_else(|_| Self::empty())
    }

    /// A model from an initial matrix written as JSON: at each level
    /// (`kind`, `id`, `key`), from a name to the names that follow it and
    /// how often. `{"kind": {"Navbar": {"DataTable": 6, "Tree": 2}}}`.
    pub fn from_initial(json: &str) -> Result<Self, Error> {
        let written: Written =
            serde_json::from_str(json).map_err(|e| Error::Parse(format!("initial matrix: {e}")))?;
        let mut model = Self::empty();
        model.add_initial(&written);
        Ok(model)
    }

    /// Adds an app's own initial matrix, written as for
    /// [`Self::from_initial`], to what this one holds.
    pub fn with_initial(mut self, json: &str) -> Result<Self, Error> {
        let written: Written =
            serde_json::from_str(json).map_err(|e| Error::Parse(format!("initial matrix: {e}")))?;
        self.add_initial(&written);
        Ok(self)
    }

    fn add_initial(&mut self, written: &Written) {
        for (level, rows) in written {
            let matrix = self.matrix_mut(*level);
            let keep = std::mem::replace(&mut matrix.keep, 1.0);
            for (from, row) in rows {
                for (to, n) in row {
                    matrix.observe(from, to, *n);
                }
            }
            matrix.keep = keep;
        }
    }

    /// The matrix at `level`.
    #[must_use]
    pub const fn matrix(&self, level: Level) -> &Matrix {
        match level {
            Level::Kind => &self.kinds,
            Level::Id => &self.ids,
            Level::Key => &self.keys,
        }
    }

    /// The matrix at `level`, to change.
    pub const fn matrix_mut(&mut self, level: Level) -> &mut Matrix {
        match level {
            Level::Kind => &mut self.kinds,
            Level::Id => &mut self.ids,
            Level::Key => &mut self.keys,
        }
    }

    /// Takes in a move from `from` to `to` at every level.
    pub fn observe(&mut self, from: &Component, to: &Component) {
        for level in Level::FINEST_FIRST {
            self.matrix_mut(level)
                .observe(&from.name(level), &to.name(level), 1.0);
        }
    }

    /// Learns from recorded `runs`, each the components a person went to
    /// in turn: their moves are added to the matrices, and a hidden Markov
    /// model of `states` intents is trained at `level`, for at most
    /// `rounds` rounds, telling `each` after every round.
    pub fn train(
        &mut self,
        runs: &[Vec<Component>],
        level: Level,
        states: usize,
        rounds: usize,
        each: impl FnMut(Round),
    ) {
        for lvl in Level::FINEST_FIRST {
            let keep = std::mem::replace(&mut self.matrix_mut(lvl).keep, 1.0);
            for run in runs {
                for pair in run.windows(2) {
                    self.matrix_mut(lvl)
                        .observe(&pair[0].name(lvl), &pair[1].name(lvl), 1.0);
                }
            }
            self.matrix_mut(lvl).keep = keep;
        }
        let named: Vec<Vec<String>> = runs
            .iter()
            .map(|run| run.iter().map(|c| c.name(level)).collect())
            .collect();
        let hmm = Hmm::train(&named, states, rounds, each);
        self.hmm = (hmm.seen > 0).then_some(hmm);
        self.hmm_level = level;
    }

    /// Reads a model written by [`Self::save`].
    pub fn load(path: &Path) -> Result<Self, Error> {
        let text = std::fs::read_to_string(path).map_err(|e| Error::Io(path.to_path_buf(), e))?;
        serde_json::from_str(&text).map_err(|e| Error::Parse(format!("{}: {e}", path.display())))
    }

    /// The model at `path`, or `initial` when there's none there yet. One
    /// that's there but won't read is an error, so it isn't written over.
    pub fn load_or(path: &Path, initial: impl FnOnce() -> Self) -> Result<Self, Error> {
        match std::fs::metadata(path) {
            Ok(_) => Self::load(path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(initial()),
            Err(e) => Err(Error::Io(path.to_path_buf(), e)),
        }
    }

    /// Writes it as JSON to `path`, making its folder, through a file
    /// beside it so a crash leaves the last one whole.
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::Io(dir.to_path_buf(), e))?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| Error::Parse(e.to_string()))?;
        let part = path.with_extension("json.part");
        std::fs::write(&part, text).map_err(|e| Error::Io(part.clone(), e))?;
        std::fs::rename(&part, path).map_err(|e| Error::Io(path.to_path_buf(), e))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn the_initial_matrix_reads() {
        let m = Model::from_initial(INITIAL).expect("initial.json reads");
        assert!(m.kinds.states.len() > 5);
        assert_ne!(m.kinds.next("Navbar", 3).len(), 0);
        assert_eq!(Model::initial(), m);
    }

    #[test]
    fn an_app_adds_its_own() {
        let m = Model::initial()
            .with_initial(r#"{"id": {"DataTable@articles": {"Drawer@reader": 5}}}"#)
            .expect("reads");
        assert_eq!(m.ids.next("DataTable@articles", 1)[0].0, "Drawer@reader");
        assert!(Model::initial().with_initial("{").is_err());
    }

    #[test]
    fn saves_and_loads() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("models/intent.json");
        let fresh = Model::load_or(&path, Model::initial).expect("none yet");
        assert_eq!(fresh, Model::initial());
        let mut m = Model::initial();
        let a = Component::new("DataTable").key("list");
        let b = Component::new("Drawer").key("reader");
        m.train(
            &[vec![a.clone(), b.clone(), a, b]],
            Level::Key,
            2,
            20,
            |_| {},
        );
        assert!(m.hmm.is_some());
        m.save(&path).expect("saves");
        assert_eq!(Model::load(&path).expect("loads"), m);
        std::fs::write(&path, "nonsense").expect("writes");
        assert!(Model::load_or(&path, Model::initial).is_err());
    }
}
