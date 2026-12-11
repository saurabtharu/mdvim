use arboard::Clipboard;
use ratatui::widgets::ListState;
use ratatui_image::{picker::Picker, protocol::Protocol};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::images::ImageCache;
use crate::tree::{
    TreeNode, TreeOptions, VisibleNode, build_roots, collect_expanded, expand_to_path, find_node,
    find_node_mut, flatten, is_markdown_path, restore_expanded, walk_matches,
};

#[derive(Clone, Copy, Debug)]
pub struct SelectionRange {
    pub start: (u16, u16), // (col, row)
    pub end: (u16, u16),   // (col, row)
}

/// Which pane currently has focus for navigation/scrolling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusedPane {
    FileTree,
    Preview,
}

pub struct App {
    /// Directory the tree is rooted at (canonicalized).
    pub root_dir: PathBuf,
    /// Lazily-loaded tree model; only expanded dirs have children loaded.
    pub tree_roots: Vec<TreeNode>,
    /// Flattened rows currently shown in the tree (or search results).
    pub visible: Vec<VisibleNode>,
    /// First visible row index, updated by the UI after each draw (for mouse).
    pub tree_scroll_offset: usize,
    pub show_hidden: bool,
    pub markdown_only: bool,
    /// `/` search/filter prompt state.
    pub search_active: bool,
    pub search_query: String,
    pre_search_path: Option<PathBuf>,
    /// `?` help popup.
    pub show_help: bool,
    /// Transient message shown in the footer (errors, confirmations).
    pub status_message: Option<String>,
    pub selected: usize,
    pub markdown: String,
    pub show_tree: bool,
    pub scroll_offset: u16,
    pub max_scroll: u16,
    pub last_key: Option<char>,
    /// Which pane is currently focused when the tree is visible.
    pub focused_pane: FocusedPane,
    /// Percentage of the screen width used by the file tree (10–80).
    pub tree_width_percentage: u16,
    /// Last rendered terminal width (columns) so mouse resizing can map pixels to %.
    pub last_area_width: u16,
    /// Last rendered tree width in columns.
    pub last_tree_width_px: u16,
    /// Whether the user is currently dragging the tree/preview divider.
    pub dragging_divider: bool,
    /// Last mouse click time for double-click detection (milliseconds since epoch).
    pub last_click_time: Option<u64>,
    /// Last clicked file index for double-click detection.
    pub last_clicked_file: Option<usize>,
    /// Current syntax highlighting theme.
    pub current_theme: String,
    /// List of available themes.
    pub available_themes: Vec<String>,
    /// Whether to show the theme selection list.
    pub show_theme_list: bool,
    /// State for the theme selection list.
    pub theme_list_state: ListState,

    // Text Selection
    pub selection: Option<SelectionRange>,
    // Clipboard
    #[allow(dead_code)] // Keep it for now even if only used in methods
    pub clipboard: Option<Clipboard>,

    /// Terminal image protocol picker (Kitty, iTerm2, Sixel, or half-blocks fallback).
    pub image_picker: Picker,
    pub image_cache: ImageCache,
    /// Path of the markdown file being viewed (for resolving relative image paths).
    pub current_file: Option<PathBuf>,
}

impl App {
    pub fn new() -> Self {
        Self::new_with_path(None)
    }

    /// Start from an optional CLI path: a directory roots the tree there,
    /// a file is opened with its ancestors expanded (tree rooted at cwd).
    pub fn new_with_path(arg: Option<PathBuf>) -> Self {
        let cwd = fs::canonicalize(".").unwrap_or_else(|_| PathBuf::from("."));
        let mut status_message: Option<String> = None;
        let (root_dir, initial_file) = match &arg {
            Some(p) if p.is_dir() => {
                let root = fs::canonicalize(p).unwrap_or_else(|_| p.clone());
                let initial = find_readme(&root);
                (root, initial)
            }
            Some(p) if p.is_file() => {
                let file = fs::canonicalize(p).unwrap_or_else(|_| p.clone());
                (cwd, Some(file))
            }
            Some(p) => {
                status_message = Some(format!("Not found: {}", p.display()));
                (cwd.clone(), find_readme(&cwd))
            }
            None => (cwd.clone(), find_readme(&cwd)),
        };

        let options = TreeOptions::default();
        let mut tree_roots = build_roots(&root_dir, options);
        if let Some(file) = &initial_file {
            expand_to_path(&mut tree_roots, file, options);
        }
        let mut visible = Vec::new();
        flatten(&tree_roots, &mut visible);
        let selected = initial_file
            .as_ref()
            .and_then(|f| visible.iter().position(|n| &n.path == f))
            .unwrap_or(0);
        let markdown = match &initial_file {
            Some(f) => fs::read_to_string(f).unwrap_or_else(|_| "Unable to read file".to_string()),
            None => "No README.md found.\n\nUse the tree (Enter/l) to expand a folder and open a file, or press `?` for help."
                .to_string(),
        };
        let image_picker = Picker::from_query_stdio()
            .unwrap_or_else(|_| Picker::from_fontsize((10, 20)));

        Self {
            root_dir,
            tree_roots,
            visible,
            tree_scroll_offset: 0,
            show_hidden: false,
            markdown_only: false,
            search_active: false,
            search_query: String::new(),
            pre_search_path: None,
            show_help: false,
            status_message,
            selected,
            markdown,
            show_tree: true,
            scroll_offset: 0,
            max_scroll: 0,
            last_key: None,
            focused_pane: FocusedPane::FileTree,
            tree_width_percentage: 20,
            last_area_width: 0,
            last_tree_width_px: 0,
            dragging_divider: false,
            last_click_time: None,
            last_clicked_file: None,
            current_theme: "TokyoNight".to_string(),
            available_themes: crate::syntax::get_available_themes(),
            show_theme_list: false,
            theme_list_state: ListState::default(),
            selection: None,
            clipboard: Clipboard::new().ok(),
            image_picker,
            image_cache: ImageCache::new(),
            current_file: initial_file,
        }
    }

    pub fn load_image(&mut self, url: &str, max_width: u16) -> Option<&Protocol> {
        let current_file = self.current_file.as_deref();
        self.image_cache
            .load(&self.image_picker, url, max_width, current_file)
    }

    pub fn cached_image(&self, url: &str, max_width: u16) -> Option<&Protocol> {
        self.image_cache.get(url, max_width)
    }

    pub fn tree_options(&self) -> TreeOptions {
        TreeOptions {
            show_hidden: self.show_hidden,
            markdown_only: self.markdown_only,
        }
    }

    pub fn selected_node(&self) -> Option<&VisibleNode> {
        self.visible.get(self.selected)
    }

    pub fn selected_path(&self) -> Option<&PathBuf> {
        self.selected_node().map(|n| &n.path)
    }

    /// Path of the open file relative to the tree root, for titles/footers.
    pub fn current_file_display(&self) -> String {
        match &self.current_file {
            Some(f) => f
                .strip_prefix(&self.root_dir)
                .unwrap_or(f)
                .display()
                .to_string(),
            None => "Markdown Preview".to_string(),
        }
    }

    /// Rebuild the flattened visible rows from the tree (or search results).
    pub fn rebuild_visible(&mut self) {
        if self.search_active && !self.search_query.is_empty() {
            let mut out = Vec::new();
            walk_matches(
                &self.root_dir.clone(),
                &self.search_query.clone(),
                self.tree_options(),
                &mut out,
            );
            self.visible = out;
        } else {
            let mut out = Vec::new();
            flatten(&self.tree_roots, &mut out);
            self.visible = out;
        }
        if self.selected >= self.visible.len() {
            self.selected = self.visible.len().saturating_sub(1);
        }
    }

    fn select_visible_path(&mut self, path: &Path) {
        if let Some(pos) = self.visible.iter().position(|n| n.path == path) {
            self.selected = pos;
        }
    }

    /// Expand ancestors of `path`, rebuild, and select it in the tree.
    pub fn reveal_path(&mut self, path: &Path) {
        let options = self.tree_options();
        expand_to_path(&mut self.tree_roots, path, options);
        self.rebuild_visible();
        self.select_visible_path(path);
    }

    /// Rescan the tree, preserving expanded folders and the selection.
    pub fn reload_tree(&mut self) {
        let selected_path = self.selected_path().cloned();
        let mut expanded = HashSet::new();
        collect_expanded(&self.tree_roots, &mut expanded);
        self.tree_roots = build_roots(&self.root_dir.clone(), self.tree_options());
        restore_expanded(&mut self.tree_roots, &expanded, self.tree_options());
        self.rebuild_visible();
        if let Some(p) = &selected_path {
            self.select_visible_path(p);
        }
        self.status_message = Some("Tree refreshed".to_string());
        self.last_key = None;
    }

    pub fn toggle_hidden(&mut self) {
        self.show_hidden = !self.show_hidden;
        self.reload_tree();
        self.status_message = Some(if self.show_hidden {
            "Showing hidden files".to_string()
        } else {
            "Hiding hidden files".to_string()
        });
    }

    pub fn toggle_markdown_only(&mut self) {
        self.markdown_only = !self.markdown_only;
        self.reload_tree();
        self.status_message = Some(if self.markdown_only {
            "Markdown files only".to_string()
        } else {
            "Showing all files".to_string()
        });
    }

    // --- Search (`/`) -------------------------------------------------

    pub fn start_search(&mut self) {
        if !self.show_tree {
            self.toggle_tree();
        }
        self.focus_tree();
        self.pre_search_path = self.selected_path().cloned();
        self.search_active = true;
        self.search_query.clear();
        self.rebuild_visible();
    }

    pub fn cancel_search(&mut self) {
        self.search_active = false;
        self.search_query.clear();
        let prev = self.pre_search_path.take();
        self.rebuild_visible();
        if let Some(p) = &prev {
            self.select_visible_path(p);
        }
        self.last_key = None;
    }

    pub fn push_search_char(&mut self, c: char) {
        self.search_query.push(c);
        self.selected = 0;
        self.rebuild_visible();
    }

    pub fn pop_search_char(&mut self) {
        self.search_query.pop();
        self.selected = 0;
        self.rebuild_visible();
    }

    /// Jump to the selected search result: reveal it in the tree and open it.
    pub fn confirm_search(&mut self) {
        let Some(path) = self.selected_path().cloned() else {
            self.cancel_search();
            return;
        };
        let is_file = path.is_file();
        self.search_active = false;
        self.search_query.clear();
        self.pre_search_path = None;
        self.reveal_path(&path);
        if is_file {
            self.load_file(&path);
            self.focus_preview();
        }
        self.last_key = None;
    }

    pub fn toggle_tree(&mut self) {
        self.show_tree = !self.show_tree;
        if !self.show_tree {
            // When the tree is hidden, always treat the preview as focused.
            self.focused_pane = FocusedPane::Preview;
        } else {
            // When showing the tree, focus it by default.
            self.focused_pane = FocusedPane::FileTree;
        }
    }

    pub fn toggle_focus(&mut self) {
        if !self.show_tree {
            // Only the preview is visible.
            self.focused_pane = FocusedPane::Preview;
            return;
        }
        self.focused_pane = match self.focused_pane {
            FocusedPane::FileTree => FocusedPane::Preview,
            FocusedPane::Preview => FocusedPane::FileTree,
        };
    }

    pub fn focus_tree(&mut self) {
        if self.show_tree {
            self.focused_pane = FocusedPane::FileTree;
        }
    }

    pub fn focus_preview(&mut self) {
        self.focused_pane = FocusedPane::Preview;
    }

    pub fn increase_tree_width(&mut self) {
        if self.show_tree {
            // Clamp to avoid too small/too large tree.
            self.tree_width_percentage = (self.tree_width_percentage + 2).min(80);
        }
    }

    pub fn decrease_tree_width(&mut self) {
        if self.show_tree {
            self.tree_width_percentage = self.tree_width_percentage.saturating_sub(2).max(10);
        }
    }

    pub fn set_tree_width_from_column(&mut self, column: u16) {
        if !self.show_tree || self.last_area_width == 0 {
            return;
        }

        let clamped_column = column.min(self.last_area_width);
        let new_pct = ((clamped_column as u32 * 100) / self.last_area_width as u32) as u16;
        self.tree_width_percentage = new_pct.clamp(10, 80);
    }

    pub fn begin_divider_drag(&mut self) {
        if self.show_tree {
            self.dragging_divider = true;
        }
    }

    pub fn end_divider_drag(&mut self) {
        self.dragging_divider = false;
    }

    pub fn next_file(&mut self) {
        if self.selected + 1 < self.visible.len() {
            self.selected += 1;
        }
        self.last_key = None;
    }

    pub fn prev_file(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
        self.last_key = None;
    }

    pub fn tree_page_down(&mut self, amount: usize) {
        if !self.visible.is_empty() {
            self.selected = (self.selected + amount).min(self.visible.len() - 1);
        }
        self.last_key = None;
    }

    pub fn tree_page_up(&mut self, amount: usize) {
        self.selected = self.selected.saturating_sub(amount);
        self.last_key = None;
    }

    pub fn tree_to_top(&mut self) {
        self.selected = 0;
        self.last_key = None;
    }

    pub fn tree_to_bottom(&mut self) {
        self.selected = self.visible.len().saturating_sub(1);
        self.last_key = None;
    }

    pub fn scroll_down(&mut self, amount: u16) {
        self.scroll_offset = self
            .scroll_offset
            .saturating_add(amount)
            .min(self.max_scroll);
        self.last_key = None;
    }

    pub fn scroll_up(&mut self, amount: u16) {
        self.scroll_offset = self.scroll_offset.saturating_sub(amount);
        self.last_key = None;
    }

    pub fn scroll_to_top(&mut self) {
        self.scroll_offset = 0;
        self.last_key = None;
    }

    pub fn scroll_to_bottom(&mut self) {
        self.scroll_offset = self.max_scroll;
        self.last_key = None;
    }

    pub fn open_selected_file(&mut self) {
        let file_to_open = self
            .selected_file()
            .filter(|f| f.is_file())
            .cloned();
        if let Some(file) = file_to_open {
            self.markdown =
                fs::read_to_string(&file).unwrap_or_else(|_| "Unable to read file".to_string());
            self.current_file = Some(file);
            self.image_cache.clear();
            self.scroll_offset = 0;
            // After opening a file, shift focus to the preview.
            self.focus_preview();
        }
        self.last_key = None;
    }

    pub fn update_max_scroll(&mut self, line_count: u16, viewport_height: u16) {
        self.max_scroll = line_count.saturating_sub(viewport_height);
    }

    /// Select a file by index (for mouse clicks)
    pub fn select_file_by_index(&mut self, index: usize) {
        if index < self.files.len() {
            self.selected = index;
            self.last_key = None;
        }
    }

    /// Get the file index at a given row position in the tree view
    pub fn get_file_index_at_row(&self, row: u16, tree_start_row: u16) -> Option<usize> {
        if row < tree_start_row {
            return None;
        }
        let index = (row - tree_start_row) as usize;
        if index < self.files.len() {
            Some(index)
        } else {
            None
        }
    }

    /// Handle mouse click on file tree
    pub fn handle_tree_click(
        &mut self,
        row: u16,
        tree_start_row: u16,
        current_time_ms: u64,
    ) -> bool {
        // Focus tree view
        self.focus_tree();

        // Check if clicking on a file
        if let Some(index) = self.get_file_index_at_row(row, tree_start_row) {
            // Check for double-click (within 500ms and same file)
            if let Some(last_time) = self.last_click_time
                && let Some(last_file) = self.last_clicked_file
                    && last_file == index && current_time_ms.saturating_sub(last_time) < 500 {
                        // Double-click detected
                        self.select_file_by_index(index);
                        self.open_selected_file();
                        self.last_click_time = None;
                        self.last_clicked_file = None;
                        return true; // File was opened
                    }

            // Single click - select file
            self.select_file_by_index(index);
            self.last_click_time = Some(current_time_ms);
            self.last_clicked_file = Some(index);
        }
        false // File was not opened
    }

    /// Handle mouse click on preview pane
    pub fn handle_preview_click(&mut self) {
        self.focus_preview();
        self.last_click_time = None;
        self.last_clicked_file = None;
    }

    pub fn toggle_theme_list(&mut self) {
        self.show_theme_list = !self.show_theme_list;
        if self.show_theme_list {
            // Select current theme in the list
            if let Some(pos) = self
                .available_themes
                .iter()
                .position(|t| t == &self.current_theme)
            {
                self.theme_list_state.select(Some(pos));
            } else {
                self.theme_list_state.select(Some(0));
            }
        }
    }

    pub fn next_theme_selection(&mut self) {
        let i = match self.theme_list_state.selected() {
            Some(i) => {
                if i >= self.available_themes.len() - 1 {
                    0
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.theme_list_state.select(Some(i));
    }

    pub fn prev_theme_selection(&mut self) {
        let i = match self.theme_list_state.selected() {
            Some(i) => {
                if i == 0 {
                    self.available_themes.len() - 1
                } else {
                    i - 1
                }
            }
            None => 0,
        };
        self.theme_list_state.select(Some(i));
    }

    pub fn confirm_theme_selection(&mut self) {
        if let Some(i) = self.theme_list_state.selected()
            && let Some(theme) = self.available_themes.get(i) {
                self.current_theme = theme.clone();
            }
        self.show_theme_list = false;
    }

    pub fn start_selection(&mut self, col: u16, row: u16) {
        self.selection = Some(SelectionRange {
            start: (col, row),
            end: (col, row),
        });
    }

    pub fn update_selection(&mut self, col: u16, row: u16) {
        if let Some(mut sel) = self.selection {
            sel.end = (col, row);
            self.selection = Some(sel);
        }
    }

    pub fn clear_selection(&mut self) {
        self.selection = None;
    }

    pub fn copy_selection(&mut self) {
        if let Some(text) = self.get_selected_text() {
            let mut copied = false;

            // Check if running on Wayland and try wl-copy first
            if std::env::var("WAYLAND_DISPLAY").is_ok()
                && self.copy_to_system_clipboard_fallback(&text) {
                    copied = true;
                }

            // Try arboard if not copied yet
            if !copied
                && let Some(cb) = &mut self.clipboard
                    && cb.set_text(&text).is_ok() {
                        copied = true;
                    }

            // Fallback to other system tools if arboard also failed/was skipped
            if !copied {
                self.copy_to_system_clipboard_fallback(&text);
            }
        }
    }

    fn get_selected_text(&self) -> Option<String> {
        let sel = self.selection?;
        let (start_col, start_row) = sel.start;
        let (end_col, end_row) = sel.end;

        // Normalize
        let (s_col, s_row, e_col, e_row) =
            if start_row < end_row || (start_row == end_row && start_col <= end_col) {
                (start_col, start_row, end_col, end_row)
            } else {
                (end_col, end_row, start_col, start_row)
            };

        let lines: Vec<&str> = self.markdown.lines().collect();
        let mut result = String::new();

        // Scroll offset is handled in the UI/Renderer for display, but user selects VISUAL rows.
        // We receive VISUAL rows in `start_selection` and `update_selection`.
        // We passed `rel_row` which was `mouse.row - 1`.
        // The renderer calculated `start_line_idx = s_row + scroll_offset`
        // So we must do the same here.

        let start_line_idx = (s_row as usize).saturating_add(self.scroll_offset as usize);
        let end_line_idx = (e_row as usize).saturating_add(self.scroll_offset as usize);

        for (i, line) in lines.iter().enumerate() {
            if i >= start_line_idx && i <= end_line_idx {
                let len = line.chars().count();
                // Determine range for this line
                // Note: s_col is visual column. Markdown chars might be wide?
                // For simplified text selection, we assume 1 char = 1 col for string slicing,
                // which might be slightly off for CJK but "good enough" for now.

                let start = if i == start_line_idx {
                    s_col as usize
                } else {
                    0
                };
                let end = if i == end_line_idx {
                    e_col as usize
                } else {
                    len
                };

                let start = start.min(len);
                let end = end.min(len);

                if start < end {
                    let chunk: String = line.chars().skip(start).take(end - start).collect();
                    result.push_str(&chunk);
                }

                // Add newline if not the last line of selection
                if i < end_line_idx {
                    result.push('\n');
                }
            }
        }

        if result.is_empty() {
            None
        } else {
            Some(result)
        }
    }

    fn copy_to_system_clipboard_fallback(&self, text: &str) -> bool {
        // Try wl-copy (Wayland)
        if let Ok(mut child) = Command::new("wl-copy").stdin(Stdio::piped()).spawn()
            && let Some(mut stdin) = child.stdin.take()
                && stdin.write_all(text.as_bytes()).is_ok() {
                    let _ = child.wait();
                    return true;
                }

        // Try xclip (X11)
        if let Ok(mut child) = Command::new("xclip")
            .arg("-selection")
            .arg("clipboard")
            .stdin(Stdio::piped())
            .spawn()
            && let Some(mut stdin) = child.stdin.take()
                && stdin.write_all(text.as_bytes()).is_ok() {
                    let _ = child.wait();
                    return true;
                }

        // Try pbcopy (macOS)
        if let Ok(mut child) = Command::new("pbcopy").stdin(Stdio::piped()).spawn()
            && let Some(mut stdin) = child.stdin.take()
                && stdin.write_all(text.as_bytes()).is_ok() {
                    let _ = child.wait();
                    return true;
                }

        false
    }
}
