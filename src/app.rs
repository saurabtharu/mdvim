use arboard::Clipboard;
use ratatui::widgets::ListState;
use ratatui_image::{picker::Picker, protocol::Protocol};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::images::ImageCache;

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
    pub files: Vec<PathBuf>,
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
        let mut files: Vec<PathBuf> = fs::read_dir(".")
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .collect();

        // Sort files by name (case-insensitive)
        files.sort_by(|a, b| {
            let a_name = a
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            let b_name = b
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            a_name.cmp(&b_name)
        });

        let readme = PathBuf::from("README.md");
        let markdown =
            fs::read_to_string(&readme).unwrap_or_else(|_| "No README.md found".to_string());
        let image_picker = Picker::from_query_stdio()
            .unwrap_or_else(|_| Picker::from_fontsize((10, 20)));

        Self {
            files,
            selected: 0,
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
            current_file: readme.exists().then_some(readme),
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

    pub fn selected_file(&self) -> Option<&PathBuf> {
        self.files.get(self.selected)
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
        if self.selected + 1 < self.files.len() {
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
            if let Some(last_time) = self.last_click_time {
                if let Some(last_file) = self.last_clicked_file {
                    if last_file == index && current_time_ms.saturating_sub(last_time) < 500 {
                        // Double-click detected
                        self.select_file_by_index(index);
                        self.open_selected_file();
                        self.last_click_time = None;
                        self.last_clicked_file = None;
                        return true; // File was opened
                    }
                }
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
        if let Some(i) = self.theme_list_state.selected() {
            if let Some(theme) = self.available_themes.get(i) {
                self.current_theme = theme.clone();
            }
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
            if std::env::var("WAYLAND_DISPLAY").is_ok() {
                if self.copy_to_system_clipboard_fallback(&text) {
                    copied = true;
                }
            }

            // Try arboard if not copied yet
            if !copied {
                if let Some(cb) = &mut self.clipboard {
                    if cb.set_text(&text).is_ok() {
                        copied = true;
                    }
                }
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
        if let Ok(mut child) = Command::new("wl-copy").stdin(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                if stdin.write_all(text.as_bytes()).is_ok() {
                    let _ = child.wait();
                    return true;
                }
            }
        }

        // Try xclip (X11)
        if let Ok(mut child) = Command::new("xclip")
            .arg("-selection")
            .arg("clipboard")
            .stdin(Stdio::piped())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                if stdin.write_all(text.as_bytes()).is_ok() {
                    let _ = child.wait();
                    return true;
                }
            }
        }

        // Try pbcopy (macOS)
        if let Ok(mut child) = Command::new("pbcopy").stdin(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                if stdin.write_all(text.as_bytes()).is_ok() {
                    let _ = child.wait();
                    return true;
                }
            }
        }

        false
    }
}
