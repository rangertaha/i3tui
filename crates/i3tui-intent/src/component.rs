//! What a component is known by: its type, its id and its key.

use serde::{Deserialize, Serialize};

/// A component the focus went to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Component {
    /// Its type: `DataTable`, `Tree`, `Input`.
    pub kind: String,
    /// The id the app gave it, or the nearest one above it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Its key, or the nearest one above it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Where it is in the tree, `root/Stack/DataTable#list`; what's
    /// painted when it's the guess.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub path: String,
}

impl Component {
    /// A component of type `kind`, with no id or key.
    #[must_use]
    pub fn new(kind: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            ..Self::default()
        }
    }

    /// With the id `id`.
    #[must_use]
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// With the key `key`.
    #[must_use]
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// At `path` in the tree.
    #[must_use]
    pub fn path(mut self, path: impl Into<String>) -> Self {
        self.path = path.into();
        self
    }

    /// Its name at `level`: `DataTable`, `DataTable@articles`,
    /// `DataTable#list`. A missing id or key names it by its type, so
    /// every component has a name at every level. Three or more digits
    /// in a row become `N`: a key that holds a record's id
    /// (`view-article-9473`) is one component, not one per record.
    #[must_use]
    pub fn name(&self, level: Level) -> String {
        let extra = match level {
            Level::Kind => None,
            Level::Id => self.id.as_deref().map(|id| ('@', id)),
            Level::Key => self.key.as_deref().map(|key| ('#', key)),
        };
        match extra {
            Some((mark, more)) => format!("{}{mark}{}", self.kind, fold_numbers(more)),
            None => self.kind.clone(),
        }
    }
}

/// `s` with each run of three or more digits as `N`.
fn fold_numbers(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut digits = String::new();
    let flush = |digits: &mut String, out: &mut String| {
        if digits.len() >= 3 {
            out.push('N');
        } else {
            out.push_str(digits);
        }
        digits.clear();
    };
    for c in s.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
        } else {
            flush(&mut digits, &mut out);
            out.push(c);
        }
    }
    flush(&mut digits, &mut out);
    out
}

/// How finely components are told apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// By type alone: every table is one.
    Kind,
    /// By type and id.
    Id,
    /// By type and key.
    Key,
}

impl Level {
    /// Every level, finest first: the order a guess tries them in.
    pub const FINEST_FIRST: [Self; 3] = [Self::Key, Self::Id, Self::Kind];

    /// `kind`, `id` or `key`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Kind => "kind",
            Self::Id => "id",
            Self::Key => "key",
        }
    }
}

impl std::fmt::Display for Level {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn names_at_each_level() {
        let c = Component::new("DataTable").id("articles").key("list");
        assert_eq!(c.name(Level::Kind), "DataTable");
        assert_eq!(c.name(Level::Id), "DataTable@articles");
        assert_eq!(c.name(Level::Key), "DataTable#list");
        let record = Component::new("Painted").key("view-article-9473-false");
        assert_eq!(record.name(Level::Key), "Painted#view-article-N-false");
        assert_eq!(
            Component::new("Stack").key("drawer-0").name(Level::Key),
            "Stack#drawer-0"
        );
        let bare = Component::new("Tree");
        assert_eq!(bare.name(Level::Key), "Tree");
    }
}
