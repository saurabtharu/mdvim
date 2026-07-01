# Release Notes

## 🎉 mdvim - Terminal Markdown Viewer with File Tree

A fast, feature-rich terminal user interface (TUI) for viewing Markdown files with Vim-like navigation and modern mouse support.

---

## ✨ Features

### 📁 File Tree Navigation
- **Alphabetically sorted file list** - Files and directories are automatically sorted by name (case-insensitive)
- **Visual file tree** - Icons distinguish between files (📄) and directories (📁)
- **Resizable tree panel** - Adjustable width from 10% to 80% of terminal width
- **Focus highlighting** - Active pane highlighted with colored borders

### 📝 Markdown Rendering
Full support for CommonMark and GitHub Flavored Markdown (GFM):

- **Headings** - All 6 levels with distinct colors and styling
- **Tables** - Fully rendered with proper alignment (left, center, right)
  - Header rows with bold styling
  - Column separators and borders
  - Proper cell padding and alignment
- **Lists** - Ordered, unordered, and nested lists with colored bullets
- **Task lists** - Checkboxes with checked/unchecked states
- **Code blocks** - Syntax-highlighted code with language detection
- **Inline code** - Highlighted inline code snippets
- **Blockquotes** - Styled quote blocks
- **Links** - Clickable links with URL display
- **Images** - Image placeholders with URLs
- **Math** - Inline and display math support
- **Footnotes** - Footnote reference support
- **Horizontal rules** - Styled dividers
- **Strikethrough** - ~~Crossed-out text~~
- **Superscript** - Text^superscript^
- **Subscript** - Text~subscript~

### 🎨 Syntax Highlighting
Comprehensive syntax highlighting for code blocks in multiple languages:

- **Rust** (`rust`, `rs`)
- **JavaScript/TypeScript** (`javascript`, `js`, `typescript`, `ts`)
- **Python** (`python`, `py`)
- **Go** (`go`)
- **Java** (`java`)
- **C/C++** (`c`, `cpp`, `c++`)
- **Bash/Shell** (`bash`, `sh`, `shell`)
- **YAML** (`yaml`, `yml`)
- **JSON** (`json`)
- **HTML/XML** (`html`, `xml`)
- **CSS** (`css`)
- **SQL** (`sql`)

**Comment highlighting** - Comments (`//`, `#`, `/* */`) are automatically colored grey in all supported languages.

### ⌨️ Keyboard Controls

#### Navigation
- `q` - Quit application
- `j` / `k` or `↓` / `↑` - Navigate based on focused pane:
  - **File tree focused**: Move selection up/down
  - **Preview focused**: Scroll preview up/down
- `gg` - Jump to top of preview (press `g` twice)
- `G` - Jump to bottom of preview
- `Home` / `End` - Jump to top/bottom of preview

#### File Tree
- `Ctrl+n` or `t` - Toggle file tree visibility (focuses tree when shown)
- `Enter` or `o` - Open selected file (focus moves to preview after opening)

#### Focus Management
- `Ctrl+h` - Focus file tree
- `Ctrl+l` - Focus markdown preview
- `Ctrl+w` then `Ctrl+w` - Toggle focus between panes (Vim-style)

#### Scrolling
- `Ctrl+d` - Scroll down 10 lines
- `Ctrl+u` - Scroll up 10 lines
- `PageDown` - Scroll down 20 lines
- `PageUp` - Scroll up 20 lines

#### Resizing
- `Ctrl+Left` - Decrease tree width
- `Ctrl+Right` - Increase tree width

### 🖱️ Mouse Support

#### Click Actions
- **Single click on file tree** - Select file and focus tree
- **Single click on preview** - Focus preview pane
- **Double click on file** - Open file in preview (within 500ms)
- **Click and drag divider** - Resize tree/preview split dynamically

#### Scroll
- **Mouse wheel** - Scroll preview when preview is focused

### 🎯 UI/UX Features

- **Focus indicators** - Active pane highlighted with bright pink border
- **Smooth scrolling** - Natural scrolling experience
- **Dynamic layout** - Adapts to terminal size changes
- **Color-coded elements**:
  - Headings with distinct colors per level
  - Code blocks with syntax highlighting
  - Tables with styled borders
  - Links and images with visual indicators
- **Responsive design** - Works on various terminal sizes

---

## 🚀 Quick Start

### Installation

```bash
# Clone the repository
git clone <repository-url>
cd mdvim-new

# Build release version
cargo build --release

# Run
./target/release/mdvim
```

### Usage

1. Navigate to a directory containing Markdown files
2. Run `mdvim` to start the viewer
3. Use keyboard or mouse to navigate and view files
4. Press `q` to quit

---

## 🛠️ Technical Details

### Built With
- **Rust** - Systems programming language
- **ratatui** - Terminal UI library
- **crossterm** - Cross-platform terminal manipulation
- **pulldown-cmark** - Markdown parser with GFM extensions

### Performance
- Fast rendering with optimized markdown parsing
- Efficient terminal updates
- Low memory footprint

### Compatibility
- Works on Linux, macOS, and Windows
- Supports all modern terminals with true color support
- Mouse support requires terminal mouse capability

---

## 📋 Keyboard Shortcuts Reference

| Action | Shortcut |
|--------|----------|
| Quit | `q` |
| Toggle tree | `Ctrl+n` or `t` |
| Focus tree | `Ctrl+h` |
| Focus preview | `Ctrl+l` |
| Toggle focus | `Ctrl+w` `Ctrl+w` |
| Navigate/Scroll | `j`/`k` or `↓`/`↑` |
| Open file | `Enter` or `o` |
| Scroll fast | `Ctrl+d`/`Ctrl+u` |
| Scroll page | `PageDown`/`PageUp` |
| Jump to top | `gg` or `Home` |
| Jump to bottom | `G` or `End` |
| Resize tree | `Ctrl+Left`/`Ctrl+Right` |

---

## 🎨 Screenshots

*Add screenshots of the application here*

---

## 🙏 Acknowledgments

Built with love for the terminal and markdown community.

---

## 📝 License

*Add your license information here*

---

## 🔗 Links

- Repository: *Add repository URL*
- Issues: *Add issues URL*
- Documentation: *Add documentation URL*
