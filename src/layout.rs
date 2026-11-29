//! Recursive declarative layout backed by Ratatui's constraint solver.
use clap::Args;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{Frame, layout::{Constraint, Direction, Layout, Rect}, style::{Color, Style, Modifier}, layout::Alignment, widgets::{Block, Borders, BorderType, Padding, Paragraph, Wrap}};
use serde::Deserialize;
use std::{io, path::PathBuf};

#[derive(Debug, Args)]
pub struct LayoutArgs {
    file: PathBuf,
    /// Validate the tree without opening a terminal.
    #[arg(long)]
    dry_run: bool,
    /// Use a compact inline viewport instead of fullscreen.
    #[arg(long)]
    inline: bool,
    #[arg(long, default_value_t = 20)]
    height: u16,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document { version: u32, root: Node }

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Size { Fixed(u16), Percent(u16), Min(u16), Max(u16), Fill(u16) }

impl Size {
    fn constraint(&self) -> Constraint {
        match *self {
            Self::Fixed(n) => Constraint::Length(n),
            Self::Percent(n) => Constraint::Percentage(n),
            Self::Min(n) => Constraint::Min(n),
            Self::Max(n) => Constraint::Max(n),
            Self::Fill(n) => Constraint::Fill(n),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Child {
    size: Size,
    node: Node,
}

/// Optional colors inherit from the enclosing panel; absent fields preserve defaults.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Paint {
    fg: Option<String>,
    bg: Option<String>,
    #[serde(default)]
    bold: bool,
}

impl Paint {
    fn apply(&self, inherited: Style) -> Style {
        let mut style = inherited;
        if let Some(color) = self.fg.as_ref().and_then(|c| c.parse::<Color>().ok()) { style = style.fg(color); }
        if let Some(color) = self.bg.as_ref().and_then(|c| c.parse::<Color>().ok()) { style = style.bg(color); }
        if self.bold { style = style.add_modifier(Modifier::BOLD); }
        style
    }
    fn validate(&self) -> io::Result<()> {
        for color in [&self.fg, &self.bg].into_iter().flatten() {
            color.parse::<Color>().map_err(|_| io::Error::other(format!("invalid layout color {color:?}")))?;
        }
        Ok(())
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Border { #[default] Plain, Rounded, Double, Thick, None }

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Align { #[default] Left, Center, Right }

/// Each container owns its children; rendering borrows the tree without cloning.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Node {
    Row { children: Vec<Child>, #[serde(default)] gap: u16 },
    Column { children: Vec<Child>, #[serde(default)] gap: u16 },
    Panel { title: String, child: Box<Node>, #[serde(default)] padding: u16, #[serde(default)] border: Border, #[serde(default)] style: Paint },
    Text { text: String, #[serde(default)] align: Align, #[serde(default)] style: Paint },
    Spacer,
    Divider,
}

fn validate(node: &Node, depth: usize) -> io::Result<()> {
    if depth > 32 { return Err(io::Error::other("layout nesting exceeds 32 levels")); }
    match node {
        Node::Row { children, .. } | Node::Column { children, .. } => {
            for child in children {
                if matches!(child.size, Size::Percent(n) if n > 100) || matches!(child.size, Size::Fill(0)) {
                    return Err(io::Error::other("layout percent must be <=100 and fill must be positive"));
                }
                validate(&child.node, depth + 1)?;
            }
        }
        Node::Panel { child, style, .. } => { style.validate()?; validate(child, depth + 1)?; }
        Node::Text { style, .. } => style.validate()?,
        _ => {}
    }
    Ok(())
}

/// Ratatui recalculates constraints on each frame, including terminal resize.
fn render(frame: &mut Frame<'_>, area: Rect, node: &Node, inherited: Style) {
    if area.width == 0 || area.height == 0 { return; }
    match node {
        Node::Row { children } | Node::Column { children } => {
            if children.is_empty() { return; }
            let direction = if matches!(node, Node::Row { .. }) { Direction::Horizontal } else { Direction::Vertical };
            let regions = Layout::default().direction(direction)
                .spacing(*gap).constraints(children.iter().map(|child| child.size.constraint()).collect::<Vec<_>>()).split(area);
            for (child, region) in children.iter().zip(regions.iter()) { render(frame, *region, &child.node, inherited); }
        }
        Node::Panel { title, child, padding, border, style } => {
            let paint = style.apply(inherited);
            let borders = if matches!(border, Border::None) { Borders::NONE } else { Borders::ALL };
            let border_type = match border { Border::Rounded => BorderType::Rounded, Border::Double => BorderType::Double, Border::Thick => BorderType::Thick, _ => BorderType::Plain };
            let block = Block::default().title(title.as_str()).borders(borders).border_type(border_type).padding(Padding::uniform(*padding)).style(paint);
            let inner = block.inner(area);
            frame.render_widget(block, area);
            render(frame, inner, child, paint);
        }
        Node::Text { text, align, style } => {
            let alignment = match align { Align::Left => Alignment::Left, Align::Center => Alignment::Center, Align::Right => Alignment::Right };
            frame.render_widget(Paragraph::new(text.as_str()).style(style.apply(inherited)).alignment(alignment).wrap(Wrap { trim: false }), area);
        }
        Node::Divider => frame.render_widget(Paragraph::new("─".repeat(usize::from(area.width))).style(inherited), area),
        Node::Spacer => {}
    }
}

pub fn run(args: &LayoutArgs) -> io::Result<i32> {
    let bytes = crate::catalog::read_source(&args.file)?;
    let document: Document = crate::config::decode(&bytes, Some(&args.file))?;
    if document.version != 1 { return Err(io::Error::other("unsupported layout version; expected 1")); }
    validate(&document.root, 0)?;
    if args.dry_run { return Ok(0); }
    let height = args.height.max(1).min(crossterm::terminal::size()?.1.max(1));
    let mut session = crate::terminal_session::TerminalSession::new(!args.inline, height, "layout requires a terminal")?;
    session.terminal.hide_cursor()?;
    loop {
        session.terminal.draw(|frame| { let area = frame.area(); render(frame, area, &document.root, Style::default()); })?;
        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                if key.code == KeyCode::Esc || key.code == KeyCode::Char('q') { return Ok(0); }
                if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) { return Ok(130); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_percent() {
        let node: Node = serde_json::from_str(r#"{"type":"row","children":[{"size":{"percent":101},"node":{"type":"spacer"}}]}"#).unwrap();
        assert!(validate(&node, 0).is_err());
    }
}
