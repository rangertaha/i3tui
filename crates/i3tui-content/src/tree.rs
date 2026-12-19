//! A tree read as it opens: each node's children are read the first
//! time it opens, and kept until they're read again. [`Forest`] holds
//! what was read and what's open, both by path (the keys from the root
//! down), and gives the lines the open nodes show. Where the children
//! come from is the caller's, a closure each time, so a tree over a
//! folder, a value or a source in memory is the same tree.
//!
//! ```
//! use i3tui_content::tree::{Forest, Node};
//!
//! let mut forest = Forest::new();
//! let mut read = |path: &[String], _: Option<&()>| -> Vec<Node> {
//!     if path.len() >= 2 {
//!         return Vec::new();
//!     }
//!     vec![Node::new("a", "a", true), Node::new("b", "b", false)]
//! };
//! assert_eq!(forest.shown(&mut read).len(), 2);
//! forest.set_open(&["a".to_owned()], true);
//! assert_eq!(forest.shown(&mut read).len(), 4);
//! ```

use std::collections::{HashMap, HashSet};

/// A node: its key among its siblings, its label, whether it may have
/// children (they're read when it opens), and what it stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node<T = ()> {
    /// Its key among its siblings: a part of a path.
    pub key: String,
    /// What it shows.
    pub label: String,
    /// Whether it may have children.
    pub branch: bool,
    /// What it stands for.
    pub item: T,
}

impl Node {
    /// A node `key`, showing `label`, a branch or a leaf.
    #[must_use]
    pub fn new(key: &str, label: &str, branch: bool) -> Self {
        Self::with(key, label, branch, ())
    }
}

impl<T> Node<T> {
    /// A node `key`, showing `label`, a branch or a leaf, for `item`.
    #[must_use]
    pub fn with(key: &str, label: &str, branch: bool, item: T) -> Self {
        Self {
            key: key.to_owned(),
            label: label.to_owned(),
            branch,
            item,
        }
    }
}

/// One line showing: a node, its level, its path, whether it's open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown<T = ()> {
    /// The node.
    pub node: Node<T>,
    /// Its level: 0 for the root's children.
    pub depth: usize,
    /// Its path.
    pub path: Vec<String>,
    /// Whether it's open.
    pub open: bool,
}

/// What reads a node's children: its path and, but for the root's, the
/// node itself.
pub trait Read<T>: FnMut(&[String], Option<&T>) -> Vec<Node<T>> {}

impl<T, F: FnMut(&[String], Option<&T>) -> Vec<Node<T>>> Read<T> for F {}

/// What was read of a tree and what's open in it.
#[derive(Debug, Clone)]
pub struct Forest<T = ()> {
    /// Each node's children as read, by its path.
    read: HashMap<Vec<String>, Vec<Node<T>>>,
    open: HashSet<Vec<String>>,
}

impl<T> Default for Forest<T> {
    fn default() -> Self {
        Self {
            read: HashMap::new(),
            open: HashSet::new(),
        }
    }
}

impl<T: Clone> Forest<T> {
    /// Nothing read, nothing open.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The children of `path`, read with `read` the first time.
    pub fn children(&mut self, path: &[String], read: &mut impl Read<T>) -> Vec<Node<T>> {
        if let Some(kept) = self.read.get(path) {
            return kept.clone();
        }
        let item = self.item(path).cloned();
        let children = read(path, item.as_ref());
        self.read.insert(path.to_vec(), children.clone());
        children
    }

    /// The children of `path` already read, if they were.
    #[must_use]
    pub fn read_of(&self, path: &[String]) -> Option<&[Node<T>]> {
        self.read.get(path).map(Vec::as_slice)
    }

    /// What the node at `path` stands for, if its parent's children were
    /// read. The root has none.
    #[must_use]
    pub fn item(&self, path: &[String]) -> Option<&T> {
        let (key, parent) = path.split_last()?;
        self.read
            .get(parent)?
            .iter()
            .find(|node| node.key == *key)
            .map(|node| &node.item)
    }

    /// The lines showing, top to bottom: each open node's children under
    /// it, read as they're first shown.
    pub fn shown(&mut self, read: &mut impl Read<T>) -> Vec<Shown<T>> {
        let mut lines = Vec::new();
        self.walk(&[], 0, read, &mut lines);
        lines
    }

    fn walk(
        &mut self,
        path: &[String],
        depth: usize,
        read: &mut impl Read<T>,
        lines: &mut Vec<Shown<T>>,
    ) {
        for node in self.children(path, read) {
            let mut at = path.to_vec();
            at.push(node.key.clone());
            let open = node.branch && self.open.contains(&at);
            lines.push(Shown {
                node,
                depth,
                path: at.clone(),
                open,
            });
            if open {
                self.walk(&at, depth + 1, read, lines);
            }
        }
    }

    /// Whether the node at `path` is open.
    #[must_use]
    pub fn is_open(&self, path: &[String]) -> bool {
        self.open.contains(path)
    }

    /// Opens or closes the node at `path`. Whether that changed it.
    pub fn set_open(&mut self, path: &[String], open: bool) -> bool {
        if open {
            self.open.insert(path.to_vec())
        } else {
            self.open.remove(path)
        }
    }

    /// Every node closed but those `keep` says.
    pub fn close_all(&mut self, keep: impl Fn(&[String]) -> bool) {
        self.open.retain(|path| keep(path));
    }

    /// Every branch read so far opened.
    pub fn open_read(&mut self) {
        let branches: Vec<Vec<String>> = self
            .read
            .iter()
            .flat_map(|(path, children)| {
                children.iter().filter(|node| node.branch).map(|node| {
                    let mut at = path.clone();
                    at.push(node.key.clone());
                    at
                })
            })
            .collect();
        self.open.extend(branches);
    }

    /// Forgets what was read at and under `path`, so it's read again on
    /// its next showing.
    pub fn forget(&mut self, path: &[String]) {
        self.read.retain(|read, _| !read.starts_with(path));
    }

    /// Forgets the children read of `path` alone, not what's under them.
    pub fn forget_only(&mut self, path: &[String]) {
        self.read.remove(path);
    }

    /// Every node read so far, with its path, in no order.
    pub fn every(&self) -> impl Iterator<Item = (Vec<String>, &Node<T>)> {
        self.read.iter().flat_map(|(path, children)| {
            children.iter().map(move |node| {
                let mut at = path.clone();
                at.push(node.key.clone());
                (at, node)
            })
        })
    }
}
