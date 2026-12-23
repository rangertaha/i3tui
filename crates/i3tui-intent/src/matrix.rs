//! A transition matrix that learns as it's used.

use serde::{Deserialize, Serialize};

/// How often each state followed each other one, and so how likely it is
/// to: `P(to | from)`.
///
/// Counts fade a little each time their row is added to, so what a person
/// does now outweighs what they did long ago. A state never seen to
/// follow another still has a small chance, by `smoothing`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Matrix {
    /// The states, by name, in the order of the rows and columns.
    pub states: Vec<String>,
    /// `counts[from][to]`, faded.
    pub counts: Vec<Vec<f64>>,
    /// What's kept of a row's counts each time it's added to: 1 keeps all.
    #[serde(default = "keep_default")]
    pub keep: f64,
    /// Spread over a row's states when they're turned into chances.
    #[serde(default = "smoothing_default")]
    pub smoothing: f64,
    /// The most states it holds; past that a new one isn't learned.
    #[serde(default = "most_default")]
    pub most: usize,
}

const fn keep_default() -> f64 {
    0.995
}

const fn smoothing_default() -> f64 {
    0.5
}

const fn most_default() -> usize {
    512
}

impl Default for Matrix {
    fn default() -> Self {
        Self {
            states: Vec::new(),
            counts: Vec::new(),
            keep: keep_default(),
            smoothing: smoothing_default(),
            most: most_default(),
        }
    }
}

impl Matrix {
    /// An empty one.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Where `state` is, if it's known.
    #[must_use]
    pub fn index(&self, state: &str) -> Option<usize> {
        self.states.iter().position(|s| s == state)
    }

    /// Where `state` is, adding it when there's room.
    fn index_or_add(&mut self, state: &str) -> Option<usize> {
        if let Some(i) = self.index(state) {
            return Some(i);
        }
        if self.states.len() >= self.most {
            return None;
        }
        self.states.push(state.to_owned());
        for row in &mut self.counts {
            row.push(0.0);
        }
        self.counts.push(vec![0.0; self.states.len()]);
        Some(self.states.len() - 1)
    }

    /// Takes in that `to` followed `from`, `weight` times.
    pub fn observe(&mut self, from: &str, to: &str, weight: f64) {
        let (Some(i), Some(j)) = (self.index_or_add(from), self.index_or_add(to)) else {
            return;
        };
        let keep = self.keep;
        let row = &mut self.counts[i];
        for c in row.iter_mut() {
            *c *= keep;
        }
        row[j] += weight;
    }

    /// How many moves out of `from` it has, faded.
    #[must_use]
    pub fn seen(&self, from: &str) -> f64 {
        self.index(from)
            .map_or(0.0, |i| self.counts[i].iter().sum())
    }

    /// `P(to | from)`.
    #[must_use]
    pub fn chance(&self, from: &str, to: &str) -> f64 {
        let (Some(i), Some(j)) = (self.index(from), self.index(to)) else {
            return 0.0;
        };
        self.row(i)[j]
    }

    /// Row `i` as chances, summing to 1.
    #[allow(clippy::cast_precision_loss)]
    fn row(&self, i: usize) -> Vec<f64> {
        let n = self.states.len() as f64;
        let total: f64 = self.counts[i].iter().sum::<f64>() + self.smoothing;
        self.counts[i]
            .iter()
            .map(|c| (c + self.smoothing / n) / total)
            .collect()
    }

    /// The states likeliest to follow `from`, at most `n`, likeliest
    /// first. Empty when `from` is unknown.
    #[must_use]
    pub fn next(&self, from: &str, n: usize) -> Vec<(&str, f64)> {
        let Some(i) = self.index(from) else {
            return Vec::new();
        };
        let mut out: Vec<(&str, f64)> = self
            .states
            .iter()
            .map(String::as_str)
            .zip(self.row(i))
            .collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1));
        out.truncate(n);
        out
    }

    /// The whole matrix as chances: `[from][to]`, each row summing to 1.
    #[must_use]
    pub fn chances(&self) -> Vec<Vec<f64>> {
        (0..self.states.len()).map(|i| self.row(i)).collect()
    }

    /// Adds `other`'s counts to these, `weight` times each.
    pub fn absorb(&mut self, other: &Self, weight: f64) {
        for (i, from) in other.states.iter().enumerate() {
            for (j, to) in other.states.iter().enumerate() {
                let c = other.counts[i][j];
                if c > 0.0 {
                    let (Some(a), Some(b)) = (self.index_or_add(from), self.index_or_add(to))
                    else {
                        continue;
                    };
                    self.counts[a][b] += c * weight;
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn learns_what_follows() {
        let mut m = Matrix::new();
        for _ in 0..8 {
            m.observe("Table", "Drawer", 1.0);
        }
        m.observe("Table", "Input", 1.0);
        let next = m.next("Table", 3);
        assert_eq!(next[0].0, "Drawer");
        assert!(next[0].1 > 0.7, "{next:?}");
        let sum: f64 = m.chances()[0].iter().sum();
        assert!((sum - 1.0).abs() < 1e-9);
        assert!(m.chance("Table", "Table") > 0.0, "smoothed");
        assert_eq!(m.next("Nothing", 3).len(), 0);
    }

    #[test]
    fn what_is_done_now_outweighs_the_past() {
        let mut m = Matrix {
            keep: 0.9,
            ..Matrix::new()
        };
        for _ in 0..20 {
            m.observe("Table", "Drawer", 1.0);
        }
        for _ in 0..20 {
            m.observe("Table", "Input", 1.0);
        }
        assert_eq!(m.next("Table", 1)[0].0, "Input");
    }

    #[test]
    fn holds_at_most_its_limit() {
        let mut m = Matrix {
            most: 2,
            ..Matrix::new()
        };
        m.observe("a", "b", 1.0);
        m.observe("a", "c", 1.0);
        assert_eq!(m.states, ["a", "b"]);
    }
}
