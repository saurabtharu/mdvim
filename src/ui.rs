use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph},
};
use ratatui_image::Image;

use crate::app::{App, FocusedPane};
use crate::renderer::markdown_to_ratatui;

pub fn render_ui(f: &mut Frame, app: &mut App) {
    let area = f.area();

    let chunks = if app.show_tree {
        let tree = app.tree_width_percentage.min(80).max(10);
        let preview = 100u16.saturating_sub(tree);
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(tree),
                Constraint::Percentage(preview),
            ])
            .split(area)
    } else {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(100)])
            .split(area)
    };

    // Remember layout sizes for mouse-based resizing.
    app.last_area_width = area.width;
    if app.show_tree {
        app.last_tree_width_px = chunks[0].width;
    } else {
        app.last_tree_width_px = area.width;
    }

    let preview_area = chunks[if app.show_tree { 1 } else { 0 }];
    let markdown = app.markdown.clone();
    let theme = app.current_theme.clone();
    let selection = app.selection;
    let scroll_offset = app.scroll_offset;
    let rendered = markdown_to_ratatui(
        &markdown,
        &theme,
        selection,
        scroll_offset,
        preview_area,
        app,
    );
    let line_count = rendered.text.lines.len() as u16;
    let image_max_width = preview_area.width.saturating_sub(2);

    let viewport_height = if app.show_tree {
        chunks[1].height.saturating_sub(2)
    } else {
        chunks[0].height.saturating_sub(2)
    };

    app.update_max_scroll(line_count, viewport_height);

    let mut preview_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Rgb(255, 182, 193)))
        .title(" 📄 Markdown Preview ")
        .title_style(
            Style::default()
                .fg(Color::Rgb(255, 182, 193))
                .add_modifier(Modifier::BOLD),
        );

    if app.focused_pane == FocusedPane::Preview {
        preview_block = preview_block.border_style(
            Style::default()
                .fg(Color::Rgb(255, 105, 180))
                .add_modifier(Modifier::BOLD),
        );
    }

    let preview = Paragraph::new(rendered.text)
        .block(preview_block.clone())
        .scroll((app.scroll_offset, 0))
        .wrap(ratatui::widgets::Wrap { trim: false });

    let preview_inner = preview_block.inner(preview_area);

    if app.show_tree {
        let items: Vec<ListItem> = app
            .files
            .iter()
            .map(|p| {
                let name = p.file_name().unwrap_or_default().to_string_lossy();
                let icon = if p.is_dir() { "📁 " } else { "📄 " };
                ListItem::new(format!("{}{}", icon, name))
            })
            .collect();

        let mut tree_block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Rgb(135, 206, 250)))
            .title(" 📂 Files ")
            .title_style(
                Style::default()
                    .fg(Color::Rgb(135, 206, 250))
                    .add_modifier(Modifier::BOLD),
            );

        if app.focused_pane == FocusedPane::FileTree {
            tree_block = tree_block.border_style(
                Style::default()
                    .fg(Color::Rgb(255, 105, 180))
                    .add_modifier(Modifier::BOLD),
            );
        }

        let list = List::new(items)
            .block(tree_block)
            .highlight_style(
                Style::default()
                    .fg(Color::Rgb(255, 105, 180))
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("▶ ");

        let mut state = ListState::default();
        state.select(Some(app.selected));

        f.render_stateful_widget(list, chunks[0], &mut state);
        f.render_widget(preview, chunks[1]);
        render_images(f, app, &rendered.images, preview_inner, image_max_width);
    } else {
        f.render_widget(preview, chunks[0]);
        render_images(f, app, &rendered.images, preview_inner, image_max_width);
    }

    // Render theme selection popup
    if app.show_theme_list {
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Select Theme ")
            .border_style(Style::default().fg(Color::Yellow));

        let area = centered_rect(60, 40, f.area());
        f.render_widget(Clear, area); // Clear background

        let items: Vec<ListItem> = app
            .available_themes
            .iter()
            .map(|t| {
                let style = if t == &app.current_theme {
                    Style::default()
                        .fg(Color::Green)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                ListItem::new(t.as_str()).style(style)
            })
            .collect();

        let list = List::new(items).block(block).highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        );

        f.render_stateful_widget(list, area, &mut app.theme_list_state);
    }
}

fn render_images(
    f: &mut Frame,
    app: &App,
    images: &[crate::renderer::PlacedImage],
    inner: Rect,
    max_width: u16,
) {
    for placed in images {
        let Some(protocol) = app.cached_image(&placed.url, max_width) else {
            continue;
        };
        let y = placed.line as i16 - app.scroll_offset as i16;
        let img_area = protocol.area();
        let height = img_area.height as i16;
        if y + height <= 0 || y >= inner.height as i16 || y < 0 {
            continue;
        }
        let rect = Rect {
            x: inner.x,
            y: inner.y + y as u16,
            width: inner.width.min(img_area.width),
            height: img_area.height.min(inner.height.saturating_sub(y as u16)),
        };
        f.render_widget(Image::new(protocol), rect);
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}
