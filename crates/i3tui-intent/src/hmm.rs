//! A hidden Markov model of intent: what a person means to do, which no
//! one sees, shown by the components they go to, which everyone does.

use serde::{Deserialize, Serialize};

/// A discrete hidden Markov model: `start[i]`, `trans[i][j]` from intent
/// `i` to `j`, and `emit[i][s]`, how likely intent `i` is to go to
/// component `s`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hmm {
    /// The components it knows, by name.
    pub symbols: Vec<String>,
    /// Each intent's name: the component it goes to most.
    pub names: Vec<String>,
    /// How likely each intent is at first.
    pub start: Vec<f64>,
    /// `trans[i][j]`.
    pub trans: Vec<Vec<f64>>,
    /// `emit[i][s]`.
    pub emit: Vec<Vec<f64>>,
    /// The mean log-likelihood of a move, as training ended.
    pub score: f64,
    /// How many moves it was trained on.
    pub seen: usize,
}

/// What [`Hmm::train`] reports after each round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    /// Which round, from 1.
    pub round: usize,
    /// The mean log-likelihood of a move before it.
    pub score: f64,
}

/// Each entry divided by their sum, so they sum to 1.
fn norm(v: &mut [f64]) {
    let s: f64 = v.iter().sum();
    if s > 0.0 {
        for x in v.iter_mut() {
            *x /= s;
        }
    }
}

impl Hmm {
    /// `states` intents, each a little different so they can part.
    fn first(states: usize, symbols: Vec<String>, counts: &[f64]) -> Self {
        let mut seed = 0x2545_f491_u64;
        let mut wobble = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            // Within 0.5 to 1.5.
            #[allow(clippy::cast_precision_loss)]
            let w = 0.5 + (seed % 1000) as f64 / 1000.0;
            w
        };
        let mut start: Vec<f64> = (0..states).map(|_| wobble()).collect();
        norm(&mut start);
        let trans = (0..states)
            .map(|i| {
                let mut row: Vec<f64> = (0..states)
                    .map(|j| if i == j { 4.0 } else { wobble() })
                    .collect();
                norm(&mut row);
                row
            })
            .collect();
        let emit = (0..states)
            .map(|_| {
                let mut row: Vec<f64> = counts.iter().map(|c| (c + 1.0) * wobble()).collect();
                norm(&mut row);
                row
            })
            .collect();
        Self {
            symbols,
            names: vec![String::new(); states],
            start,
            trans,
            emit,
            score: f64::NEG_INFINITY,
            seen: 0,
        }
    }

    /// How many intents it has.
    #[must_use]
    pub fn states(&self) -> usize {
        self.start.len()
    }

    /// Where `symbol` is, if it's known.
    #[must_use]
    pub fn symbol(&self, symbol: &str) -> Option<usize> {
        self.symbols.iter().position(|s| s == symbol)
    }

    /// The scaled forward pass: each step's intent weights, summing to 1,
    /// and each step's scale.
    fn forward(&self, seq: &[usize]) -> (Vec<Vec<f64>>, Vec<f64>) {
        let n = self.states();
        let mut alpha: Vec<Vec<f64>> = Vec::with_capacity(seq.len());
        let mut scale = Vec::with_capacity(seq.len());
        for (t, &o) in seq.iter().enumerate() {
            let mut a: Vec<f64> = (0..n)
                .map(|j| {
                    let came = if t == 0 {
                        self.start[j]
                    } else {
                        (0..n).map(|i| alpha[t - 1][i] * self.trans[i][j]).sum()
                    };
                    came * self.emit[j][o]
                })
                .collect();
            let c: f64 = a.iter().sum::<f64>().max(1e-300);
            for x in &mut a {
                *x /= c;
            }
            alpha.push(a);
            scale.push(c);
        }
        (alpha, scale)
    }

    /// The scaled backward pass, with the forward pass's scales.
    fn backward(&self, seq: &[usize], scale: &[f64]) -> Vec<Vec<f64>> {
        let n = self.states();
        let mut beta = vec![vec![1.0; n]; seq.len()];
        for t in (0..seq.len().saturating_sub(1)).rev() {
            for i in 0..n {
                beta[t][i] = (0..n)
                    .map(|j| self.trans[i][j] * self.emit[j][seq[t + 1]] * beta[t + 1][j])
                    .sum::<f64>()
                    / scale[t + 1];
            }
        }
        beta
    }

    /// One round of Baum-Welch over `seqs`; the log-likelihood before it.
    fn improve(&mut self, seqs: &[Vec<usize>]) -> f64 {
        // A little of everything, so nothing seen once is ruled out.
        const PRIOR: f64 = 1e-3;
        let (n, m) = (self.states(), self.symbols.len());
        let mut start = vec![PRIOR; n];
        let mut trans = vec![vec![PRIOR; n]; n];
        let mut emit = vec![vec![PRIOR; m]; n];
        let mut loglik = 0.0;
        for seq in seqs.iter().filter(|s| !s.is_empty()) {
            let (alpha, scale) = self.forward(seq);
            let beta = self.backward(seq, &scale);
            loglik += scale.iter().map(|c| c.ln()).sum::<f64>();
            for t in 0..seq.len() {
                let gamma: Vec<f64> = (0..n).map(|i| alpha[t][i] * beta[t][i]).collect();
                let g: f64 = gamma.iter().sum::<f64>().max(1e-300);
                for i in 0..n {
                    let gi = gamma[i] / g;
                    if t == 0 {
                        start[i] += gi;
                    }
                    emit[i][seq[t]] += gi;
                }
                if t + 1 < seq.len() {
                    for i in 0..n {
                        for j in 0..n {
                            trans[i][j] += alpha[t][i]
                                * self.trans[i][j]
                                * self.emit[j][seq[t + 1]]
                                * beta[t + 1][j]
                                / scale[t + 1];
                        }
                    }
                }
            }
        }
        norm(&mut start);
        for r in &mut trans {
            norm(r);
        }
        for r in &mut emit {
            norm(r);
        }
        self.start = start;
        self.trans = trans;
        self.emit = emit;
        loglik
    }

    /// Trains `states` intents on `runs`, sequences of component names,
    /// for at most `rounds` rounds or until it stops getting better,
    /// telling `each` after every round.
    #[must_use]
    pub fn train(
        runs: &[Vec<String>],
        states: usize,
        rounds: usize,
        mut each: impl FnMut(Round),
    ) -> Self {
        let mut symbols: Vec<String> = Vec::new();
        let seqs: Vec<Vec<usize>> = runs
            .iter()
            .map(|run| {
                run.iter()
                    .map(|s| {
                        symbols.iter().position(|x| x == s).unwrap_or_else(|| {
                            symbols.push(s.clone());
                            symbols.len() - 1
                        })
                    })
                    .collect()
            })
            .collect();
        let mut counts = vec![0.0; symbols.len()];
        for &s in seqs.iter().flatten() {
            counts[s] += 1.0;
        }
        let seen: usize = seqs.iter().map(Vec::len).sum();
        let mut hmm = Self::first(states.max(1), symbols, &counts);
        if seen == 0 {
            return hmm;
        }
        let mut last = f64::NEG_INFINITY;
        for round in 1..=rounds {
            let loglik = hmm.improve(&seqs);
            #[allow(clippy::cast_precision_loss)]
            let score = loglik / seen as f64;
            each(Round { round, score });
            hmm.score = score;
            if (score - last).abs() < 1e-5 {
                break;
            }
            last = score;
        }
        hmm.seen = seen;
        hmm.name();
        hmm
    }

    /// Names each intent after the component it goes to most.
    fn name(&mut self) {
        self.names = self
            .emit
            .iter()
            .map(|row| {
                row.iter()
                    .enumerate()
                    .max_by(|a, b| a.1.total_cmp(b.1))
                    .map_or_else(String::new, |(s, _)| self.symbols[s].clone())
            })
            .collect();
    }

    /// Where it thinks a person is before they've done anything.
    #[must_use]
    pub fn belief(&self) -> Belief {
        Belief {
            weights: self.start.clone(),
        }
    }
}

/// How sure the model is of each intent, as it's updated with each move.
#[derive(Clone, Debug, PartialEq)]
pub struct Belief {
    /// Each intent's weight, summing to 1.
    pub weights: Vec<f64>,
}

impl Belief {
    /// Takes in a move to `symbol`; an unknown one changes nothing.
    pub fn saw(&mut self, hmm: &Hmm, symbol: &str) {
        let Some(o) = hmm.symbol(symbol) else {
            return;
        };
        let n = self.weights.len().min(hmm.states());
        let mut next: Vec<f64> = (0..n)
            .map(|j| {
                let came: f64 = (0..n).map(|i| self.weights[i] * hmm.trans[i][j]).sum();
                came * hmm.emit[j][o]
            })
            .collect();
        if next.iter().sum::<f64>() > 0.0 {
            norm(&mut next);
            self.weights = next;
        }
    }

    /// The intent it's surest of, and how sure.
    #[must_use]
    pub fn intent<'h>(&self, hmm: &'h Hmm) -> Option<(&'h str, f64)> {
        self.weights
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .and_then(|(i, p)| Some((hmm.names.get(i)?.as_str(), *p)))
    }

    /// How likely each component is next, likeliest first.
    #[must_use]
    pub fn next<'h>(&self, hmm: &'h Hmm) -> Vec<(&'h str, f64)> {
        let n = self.weights.len().min(hmm.states());
        let ahead: Vec<f64> = (0..n)
            .map(|j| (0..n).map(|i| self.weights[i] * hmm.trans[i][j]).sum())
            .collect();
        let mut out: Vec<(&str, f64)> = hmm
            .symbols
            .iter()
            .enumerate()
            .map(|(s, name)| {
                let p: f64 = (0..n).map(|j| ahead[j] * hmm.emit[j][s]).sum();
                (name.as_str(), p)
            })
            .collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1));
        out
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    fn runs() -> Vec<Vec<String>> {
        // Browsing goes list, drawer, list; writing goes form, input.
        let browse = ["Table", "Drawer", "Table", "Drawer", "Table"];
        let write = ["Form", "Input", "Input", "Form", "Input"];
        let mut out = Vec::new();
        for _ in 0..10 {
            out.push(browse.iter().map(|s| (*s).to_owned()).collect());
            out.push(write.iter().map(|s| (*s).to_owned()).collect());
        }
        out
    }

    #[test]
    fn training_gets_better_and_parts_intents() {
        let mut scores = Vec::new();
        let hmm = Hmm::train(&runs(), 2, 50, |r| scores.push(r.score));
        assert!(scores.len() > 1);
        assert!(scores.last() > scores.first(), "{scores:?}");
        let mut names = hmm.names.clone();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 2, "two intents: {:?}", hmm.names);
    }

    #[test]
    fn belief_follows_what_is_seen() {
        let hmm = Hmm::train(&runs(), 2, 50, |_| {});
        let mut b = hmm.belief();
        b.saw(&hmm, "Form");
        b.saw(&hmm, "Input");
        let next = b.next(&hmm);
        let top: Vec<&str> = next.iter().take(2).map(|(s, _)| *s).collect();
        assert!(top.contains(&"Input") && top.contains(&"Form"), "{next:?}");
        b.saw(&hmm, "Nothing");
        let sum: f64 = b.weights.iter().sum();
        assert!((sum - 1.0).abs() < 1e-9);
    }

    #[test]
    fn nothing_to_train_on() {
        let hmm = Hmm::train(&[], 3, 10, |_| {});
        assert_eq!(hmm.seen, 0);
        assert_eq!(hmm.symbols.len(), 0);
    }
}
