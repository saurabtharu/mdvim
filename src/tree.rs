//! Recursive, lazily-loaded directory tree (Neo-tree/NvimTree style).
//!
//! Only the children of expanded directories are scanned, so opening a
//! large vault/home directory stays cheap. Generated/VCS directories are
//! always skipped.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Directory names that are never descended into (heavy or generated).
pub const IGNORED_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".venv",
    "venv",
    "__pycache__",
];

/// Extensions considered Markdown documents.
pub const MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown", "mdx"];

const MAX_SEARCH_RESULTS: usize = 200;

#[derive(Clone, Copy, Debug, Default)]
pub struct TreeOptions {
    pub show_hidden: bool,
    pub markdown_only: bool,
}

#[derive(Clone, Debug)]
pub struct TreeNode {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub expanded: bool,
    /// `None` until the directory is first expanded (lazy loading).
    pub children: Option<Vec<TreeNode>>,
}

impl TreeNode {
    fn new(path: PathBuf, depth: usize, is_symlink: bool) -> Self {
        let is_dir = path.is_dir();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        Self {
            path,
            name,
            depth,
            is_dir,
            is_symlink,
            expanded: false,
            children: None,
        }
    }

    pub fn ensure_loaded(&mut self, options: TreeOptions) {
        if self.is_dir && self.children.is_none() {
            self.children = Some(load_children(&self.path, self.depth + 1, options));
        }
    }
}

/// One row of the flattened, currently visible tree.
#[derive(Clone, Debug)]
pub struct VisibleNode {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
    pub expanded: bool,
}

impl VisibleNode {
    pub fn is_markdown(&self) -> bool {
        is_markdown_path(&self.path)
    }
}

pub fn is_markdown_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| {
            let e = e.to_lowercase();
            MARKDOWN_EXTENSIONS.contains(&e.as_str())
        })
}

fn is_hidden_name(name: &str) -> bool {
    name.starts_with('.') && name.len() > 1
}

fn is_ignored_dir(name: &str) -> bool {
    IGNORED_DIRS.contains(&name)
}

/// Read one directory level, sorted directories-first, then by name.
pub fn load_children(dir: &Path, child_depth: usize, options: TreeOptions) -> Vec<TreeNode> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut nodes: Vec<TreeNode> = entries
        .filter_map(|e| e.ok())
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = path.is_dir();
            if is_dir && is_ignored_dir(&name) {
                return None;
            }
            if !options.show_hidden && is_hidden_name(&name) {
                return None;
            }
            if !is_dir && options.markdown_only && !is_markdown_path(&path) {
                return None;
            }
            let is_symlink = entry.file_type().is_ok_and(|t| t.is_symlink());
            Some(TreeNode::new(path, child_depth, is_symlink))
        })
        .collect();
    nodes.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    nodes
}

/// Top-level nodes under `root` (the root itself is not shown as a row).
pub fn build_roots(root: &Path, options: TreeOptions) -> Vec<TreeNode> {
    load_children(root, 0, options)
}

/// Flatten expanded nodes into display rows.
pub fn flatten(nodes: &[TreeNode], out: &mut Vec<VisibleNode>) {
    for node in nodes {
        out.push(VisibleNode {
            path: node.path.clone(),
            name: node.name.clone(),
            depth: node.depth,
            is_dir: node.is_dir,
            expanded: node.expanded,
        });
        if node.is_dir
            && node.expanded
            && let Some(children) = &node.children
        {
            flatten(children, out);
        }
    }
}

pub fn find_node_mut<'a>(nodes: &'a mut [TreeNode], path: &Path) -> Option<&'a mut TreeNode> {
    for node in nodes {
        if node.path == path {
            return Some(node);
        }
        if node.is_dir
            && let Some(children) = &mut node.children
            && let Some(found) = find_node_mut(children, path)
        {
            return Some(found);
        }
    }
    None
}

pub fn find_node<'a>(nodes: &'a [TreeNode], path: &Path) -> Option<&'a TreeNode> {
    for node in nodes {
        if node.path == path {
            return Some(node);
        }
        if node.is_dir
            && let Some(children) = &node.children
            && let Some(found) = find_node(children, path)
        {
            return Some(found);
        }
    }
    None
}

pub fn collect_expanded(nodes: &[TreeNode], set: &mut HashSet<PathBuf>) {
    for node in nodes {
        if node.is_dir && node.expanded {
            set.insert(node.path.clone());
            if let Some(children) = &node.children {
                collect_expanded(children, set);
            }
        }
    }
}

/// Re-expand the given directories (after a reload), parents first.
pub fn restore_expanded(
    nodes: &mut [TreeNode],
    expanded: &HashSet<PathBuf>,
    options: TreeOptions,
) {
    let mut paths: Vec<&PathBuf> = expanded.iter().collect();
    paths.sort_by_key(|p| p.components().count());
    for path in paths {
        if let Some(node) = find_node_mut(nodes, path) {
            node.ensure_loaded(options);
            node.expanded = true;
        }
    }
}

/// Expand every ancestor directory of `target` so it becomes visible.
pub fn expand_to_path(nodes: &mut [TreeNode], target: &Path, options: TreeOptions) {
    let mut ancestors: Vec<&Path> = target.ancestors().skip(1).collect();
    ancestors.reverse();
    for anc in ancestors {
        if let Some(node) = find_node_mut(nodes, anc)
            && node.is_dir
        {
            node.ensure_loaded(options);
            node.expanded = true;
        }
    }
}

/// Recursively collect entries whose name contains `query` (case-insensitive).
/// Symlinked directories are listed but not descended into (cycle safety).
pub fn walk_matches(
    root: &Path,
    query: &str,
    options: TreeOptions,
    out: &mut Vec<VisibleNode>,
) {
    let needle = query.to_lowercase();
    fn visit(
        dir: &Path,
        root: &Path,
        needle: &str,
        options: TreeOptions,
        out: &mut Vec<VisibleNode>,
    ) {
        if out.len() >= MAX_SEARCH_RESULTS {
            return;
        }
        for node in load_children(dir, 0, options) {
            if out.len() >= MAX_SEARCH_RESULTS {
                return;
            }
            let depth = node
                .path
                .strip_prefix(root)
                .map(|p| p.components().count().saturating_sub(1))
                .unwrap_or(0);
            if node.name.to_lowercase().contains(needle) {
                out.push(VisibleNode {
                    path: node.path.clone(),
                    name: node.name.clone(),
                    depth,
                    is_dir: node.is_dir,
                    expanded: false,
                });
            }
            if node.is_dir && !node.is_symlink {
                visit(&node.path, root, needle, options, out);
            }
        }
    }
    visit(root, root, &needle, options, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            let n = COUNTER.fetch_add(1, Ordering::SeqCst);
            let dir = std::env::temp_dir()
                .join(format!("mdvim-tree-test-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("docs/sub")).unwrap();
            fs::create_dir_all(dir.join("target")).unwrap();
            fs::create_dir_all(dir.join(".hidden-dir")).unwrap();
            fs::write(dir.join("README.md"), "# hi").unwrap();
            fs::write(dir.join("docs/guide.md"), "# guide").unwrap();
            fs::write(dir.join("docs/sub/deep.md"), "# deep").unwrap();
            fs::write(dir.join("docs/code.rs"), "fn main() {}").unwrap();
            fs::write(dir.join(".hidden.md"), "secret").unwrap();
            fs::write(dir.join(".hidden-dir/inner.md"), "x").unwrap();
            fs::write(dir.join("target/out.md"), "generated").unwrap();
            Self(dir)
        }
        fn path(&self, rel: &str) -> PathBuf {
            self.path.join(rel)
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn names(nodes: &[VisibleNode]) -> Vec<String> {
        nodes.iter().map(|n| n.name.clone()).collect()
    }

    #[test]
    fn collapsed_tree_shows_only_top_level() {
        let t = TestDir::new();
        let roots = build_roots(&t.path, TreeOptions::default());
        let mut vis = Vec::new();
        flatten(&roots, &mut vis);
        // dirs first: docs, then README.md; hidden/target skipped
        assert_eq!(names(&vis), vec!["docs", "README.md"]);
    }

    #[test]
    fn expanding_subdirectory_reveals_nested_files() {
        let t = TestDir::new();
        let opts = TreeOptions::default();
        let mut roots = build_roots(&t.path, opts);
        let docs = t.path("docs");
        let node = find_node_mut(&mut roots, &docs).unwrap();
        node.ensure_loaded(opts);
        node.expanded = true;
        let mut vis = Vec::new();
        flatten(&roots, &mut vis);
        assert_eq!(names(&vis), vec!["docs", "sub", "guide.md", "code.rs", "README.md"]);
        assert_eq!(vis[2].depth, 1);
    }

    #[test]
    fn expand_to_path_reveals_deep_file() {
        let t = TestDir::new();
        let opts = TreeOptions::default();
        let mut roots = build_roots(&t.path, opts);
        expand_to_path(&mut roots, &t.path("docs/sub/deep.md"), opts);
        let mut vis = Vec::new();
        flatten(&roots, &mut vis);
        assert!(names(&vis).contains(&"deep.md".to_string()));
        let pos = vis.iter().position(|n| n.path == t.path("docs/sub/deep.md")).unwrap();
        assert_eq!(vis[pos].depth, 2);
    }

    #[test]
    fn hidden_toggle_and_ignored_dirs() {
        let t = TestDir::new();
        let opts = TreeOptions { show_hidden: true, markdown_only: false };
        let roots = build_roots(&t.path, opts);
        let mut vis = Vec::new();
        flatten(&roots, &mut vis);
        let got = names(&vis);
        assert!(got.contains(&".hidden.md".to_string()), "{got:?}");
        assert!(got.contains(&".hidden-dir".to_string()), "{got:?}");
        assert!(!got.contains(&"target".to_string()), "{got:?}");
        assert!(find_node(&roots, &t.path("target")).is_none());
    }

    #[test]
    fn markdown_only_keeps_dirs_and_md_files() {
        let t = TestDir::new();
        let opts = TreeOptions { show_hidden: false, markdown_only: true };
        let mut roots = build_roots(&t.path, opts);
        let docs = t.path("docs");
        let node = find_node_mut(&mut roots, &docs).unwrap();
        node.ensure_loaded(opts);
        node.expanded = true;
        let mut vis = Vec::new();
        flatten(&roots, &mut vis);
        assert_eq!(names(&vis), vec!["docs", "sub", "guide.md", "README.md"]);
    }

    #[test]
    fn walk_matches_finds_nested_files() {
        let t = TestDir::new();
        let mut out = Vec::new();
        walk_matches(&t.path, "deep", TreeOptions::default(), &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].path, t.path("docs/sub/deep.md"));
        assert_eq!(out[0].depth, 2);
    }

    #[test]
    fn restore_expanded_after_reload() {
        let t = TestDir::new();
        let opts = TreeOptions::default();
        let mut roots = build_roots(&t.path, opts);
        expand_to_path(&mut roots, &t.path("docs/sub/deep.md"), opts);
        let mut set = HashSet::new();
        collect_expanded(&roots, &mut set);
        assert!(set.contains(&t.path("docs")));
        let mut roots2 = build_roots(&t.path, opts);
        restore_expanded(&mut roots2, &set, opts);
        let mut vis = Vec::new();
        flatten(&roots2, &mut vis);
        assert!(names(&vis).contains(&"deep.md".to_string()));
    }
}
