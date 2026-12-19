//! The file tree's nodes, read a folder at a time through the same
//! bounded listing the file browser uses, and what git says changed.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use i3tui_theme::Variant;

/// The most entries read of one folder.
const MOST: usize = 2000;

/// Folders the tree leaves out: build output, nobody edits it.
const SKIPPED: [&str; 2] = ["target", "node_modules"];

/// A file or folder in the tree.
#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) dir: bool,
    /// Children given up front, for a tree that isn't on disk.
    pub(crate) kids: Option<Rc<Vec<Node>>>,
}

impl Node {
    /// The folder the tree is rooted at.
    pub(crate) fn root(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            name: String::new(),
            dir: true,
            kids: None,
        }
    }

    /// What's in it: the kids it was given, else the folder read now.
    /// Hidden entries are left out, and so is build output.
    pub(crate) fn children(&self) -> Vec<Node> {
        if let Some(kids) = &self.kids {
            return kids.as_ref().clone();
        }
        if !self.dir {
            return Vec::new();
        }
        let Ok(entries) = i3tui_content::preview::folder(&self.path, false, MOST) else {
            return Vec::new();
        };
        entries
            .into_iter()
            .filter(|entry| !(entry.folder() && SKIPPED.contains(&entry.name.as_str())))
            .map(|entry| Node {
                dir: entry.folder(),
                name: entry.name,
                path: entry.path,
                kids: None,
            })
            .collect()
    }
}

/// What git says about the files under the root, by absolute path.
#[derive(Clone, Debug, Default)]
pub(crate) struct Changes {
    /// A changed file's status letter: `M`, `A`, `D`, `R` or `?`.
    pub(crate) files: HashMap<PathBuf, char>,
    /// Every folder with a changed file somewhere under it.
    pub(crate) dirs: HashSet<PathBuf>,
}

impl Changes {
    /// `files`, with the folders above each one worked out.
    pub(crate) fn new(files: HashMap<PathBuf, char>) -> Self {
        let dirs = files
            .keys()
            .flat_map(|path| path.ancestors().skip(1))
            .map(Path::to_path_buf)
            .collect();
        Self { files, dirs }
    }

    /// The letter shown after a node's name.
    pub(crate) fn note(&self, node: &Node) -> Option<String> {
        if node.dir {
            return self.dirs.contains(&node.path).then(|| "•".to_owned());
        }
        self.files.get(&node.path).map(char::to_string)
    }

    /// The colour a node takes: new files green, changed ones yellow.
    pub(crate) fn variant(&self, node: &Node) -> Option<Variant> {
        if node.dir {
            return self.dirs.contains(&node.path).then_some(Variant::Warning);
        }
        match self.files.get(&node.path)? {
            '?' | 'A' => Some(Variant::Success),
            'D' => Some(Variant::Danger),
            _ => Some(Variant::Warning),
        }
    }
}
