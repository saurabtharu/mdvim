# 🎉 mdvim v1.0.0 - Terminal Markdown Viewer

A fast, feature-rich terminal markdown viewer with Vim-like navigation and modern mouse support.

## ✨ What's New

### Core Features
- 📁 **File tree navigation** with alphabetical sorting
- 📝 **Full Markdown rendering** (CommonMark + GFM)
- 🎨 **Syntax highlighting** for 12+ programming languages
- ⌨️ **Vim-style keyboard controls**
- 🖱️ **Full mouse support** (click, double-click, drag, scroll)
- 🎯 **Focus management** between file tree and preview panes
- 📏 **Resizable layout** (keyboard + mouse drag)

### Markdown Support
- ✅ Headings (H1-H6) with color coding
- ✅ Tables with alignment (left, center, right)
- ✅ Lists (ordered, unordered, nested, task lists)
- ✅ Code blocks with syntax highlighting
- ✅ Inline code, links, images
- ✅ Math (inline and display)
- ✅ Strikethrough, superscript, subscript
- ✅ Blockquotes, footnotes, horizontal rules

### Syntax Highlighting
Supports **12+ languages**: Rust, JavaScript/TypeScript, Python, Go, Java, C/C++, Bash, YAML, JSON, HTML/XML, CSS, SQL

**Comment highlighting** - All comments (`//`, `#`, `/* */`) are automatically colored grey.

### Keyboard Shortcuts

| Action | Shortcut |
|--------|----------|
| Quit | `q` |
| Toggle tree | `Ctrl+n` or `t` |
| Focus tree/preview | `Ctrl+h` / `Ctrl+l` |
| Toggle focus | `Ctrl+w` `Ctrl+w` |
| Navigate | `j`/`k` or `↓`/`↑` |
| Open file | `Enter` or `o` |
| Scroll | `Ctrl+d`/`Ctrl+u`, `PageDown`/`PageUp` |
| Jump | `gg` (top), `G` (bottom) |
| Resize | `Ctrl+Left`/`Ctrl+Right` |

### Mouse Support
- **Click** on file tree → Select file
- **Click** on preview → Focus preview
- **Double-click** file → Open file
- **Drag divider** → Resize panels
- **Mouse wheel** → Scroll preview

## 🚀 Quick Start

```bash
cargo build --release
./target/release/mdvim
```

## 📦 Installation

```bash
git clone <repository-url>
cd mdvim-new
cargo build --release
```

## 🛠️ Built With

- Rust
- ratatui
- crossterm
- pulldown-cmark

## 📋 Requirements

- Rust stable toolchain
- Terminal with true color and mouse support

---

**Enjoy viewing your Markdown files in the terminal!** 🎊
