use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ratatui::layout::Rect;
use ratatui_image::{
    FilterType, Resize,
    picker::Picker,
    protocol::Protocol,
};

pub fn resolve_image_path(url: &str, current_file: Option<&Path>) -> Option<PathBuf> {
    if url.starts_with("http://") || url.starts_with("https://") {
        return None;
    }

    let path = Path::new(url);
    if path.is_absolute() && path.exists() {
        return Some(path.to_path_buf());
    }

    if let Some(file) = current_file {
        let base = file.parent().unwrap_or(Path::new("."));
        let joined = base.join(url);
        if joined.exists() {
            return Some(joined);
        }
    }

    let cwd = Path::new(url);
    if cwd.exists() {
        return Some(cwd.to_path_buf());
    }

    None
}

pub struct ImageCache {
    entries: HashMap<(String, u16), Protocol>,
}

impl ImageCache {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn get(&self, url: &str, max_width: u16) -> Option<&Protocol> {
        self.entries.get(&(url.to_string(), max_width))
    }

    pub fn load(
        &mut self,
        picker: &Picker,
        url: &str,
        max_width: u16,
        current_file: Option<&Path>,
    ) -> Option<&Protocol> {
        let key = (url.to_string(), max_width);
        if let std::collections::hash_map::Entry::Vacant(e) = self.entries.entry(key) {
            let path = resolve_image_path(url, current_file)?;
            let dyn_img = image::ImageReader::open(&path).ok()?.decode().ok()?;
            let bounds = Rect {
                x: 0,
                y: 0,
                width: max_width.max(1),
                height: 500,
            };
            let protocol = picker
                .new_protocol(
                    dyn_img,
                    bounds,
                    Resize::Fit(Some(FilterType::Lanczos3)),
                )
                .ok()?;
            e.insert(protocol);
        }
        self.entries.get(&(url.to_string(), max_width))
    }
}

impl Default for ImageCache {
    fn default() -> Self {
        Self::new()
    }
}
