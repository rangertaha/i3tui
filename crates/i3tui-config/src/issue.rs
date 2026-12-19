//! What's wrong in a config file, kept so the app can show it.

use std::fmt;
use std::path::{Path, PathBuf};

/// One thing in a config that didn't read: a key no section knows, a
/// value of the wrong type, a path that doesn't expand or isn't there, a
/// file that's missing or won't parse. The rest of the config still loads.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Issue {
    /// The file it's in, `None` when it's about no one file.
    pub file: Option<PathBuf>,
    /// Its line in the file, from 1, when it's on one.
    pub line: Option<usize>,
    /// The dotted key it's about, like `components.prices.rows`, empty
    /// for the file as a whole.
    pub key: String,
    /// Why, in a few words.
    pub why: String,
}

impl Issue {
    pub(crate) fn new(file: Option<&Path>, key: impl Into<String>, why: impl Into<String>) -> Self {
        Self {
            file: file.map(Path::to_path_buf),
            line: None,
            key: key.into(),
            why: why.into(),
        }
    }

    pub(crate) const fn at(mut self, line: Option<usize>) -> Self {
        self.line = line;
        self
    }
}

impl fmt::Display for Issue {
    /// `file:line: key: why`, leaving out what it doesn't have.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(file) = &self.file {
            write!(f, "{}", file.display())?;
            if let Some(line) = self.line {
                write!(f, ":{line}")?;
            }
            f.write_str(": ")?;
        }
        if !self.key.is_empty() {
            write!(f, "{}: ", self.key)?;
        }
        f.write_str(&self.why)
    }
}

#[cfg(test)]
mod tests {
    use super::Issue;
    use std::path::Path;

    #[test]
    fn it_reads_as_file_line_key_why() {
        let issue = Issue::new(Some(Path::new("a.toml")), "paths.data", "isn't set").at(Some(3));
        assert_eq!(issue.to_string(), "a.toml:3: paths.data: isn't set");
        assert_eq!(Issue::new(None, "", "no file").to_string(), "no file");
    }
}
