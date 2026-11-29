//! Recursive declarative layout backed by Ratatui's constraint solver.
use clap::Args;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{Frame, layout::{Constraint, Direction, Layout, Rect}, widgets::{Block, Borders, Paragraph, Wrap}};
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

/// Each container owns its children; rendering borrows the tree without cloning.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Node {
    Row { children: Vec<Child> },
    Column { children: Vec<Child> },
    Panel { title: String, child: Box<Node> },
    Text { text: String },
    Spacer,
    Divider,
}

fn validate(node: &Node, depth: usize) -> io::Result<()> {
    if depth > 32 { return Err(io::Error::other("layout nesting exceeds 32 levels")); }
    match node {
        Node::Row { children } | Node::Column { children } => {
            for child in children {
                if matches!(child.size, Size::Percent(n) if n > 100) || matches!(child.size, Size::Fill(0)) {
                    return Err(io::Error::other("layout percent must be <=100 and fill must be positive"));
                }
                validate(&child.node, depth + 1)?;
            }
        }
        Node::Panel { child, .. } => validate(child, depth + 1)?,
        _ => {}
    }
    Ok(())
}

/// Ratatui recalculates constraints on each frame, including terminal resize.
fn render(frame: &mut Frame<'_>, area: Rect, node: &Node) {
    if area.width == 0 || area.height == 0 { return; }
    match node {
        Node::Row { children } | Node::Column { children } => {
            if children.is_empty() { return; }
            let direction = if matches!(node, Node::Row { .. }) { Direction::Horizontal } else { Direction::Vertical };
            let regions = Layout::default().direction(direction)
                .constraints(children.iter().map(|child| child.size.constraint()).collect::<Vec<_>>()).split(area);
            for (child, region) in children.iter().zip(regions.iter()) { render(frame, *region, &child.node); }
        }
        Node::Panel { title, child } => {
            let block = Block::default().title(title.as_str()).borders(Borders::ALL);
            let inner = block.inner(area);
            frame.render_widget(block, area);
            render(frame, inner, child);
        }
        Node::Text { text } => frame.render_widget(Paragraph::new(text.as_str()).wrap(Wrap { trim: false }), area),
        Node::Divider => frame.render_widget(Paragraph::new("─".repeat(usize::from(area.width))), area),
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
        session.terminal.draw(|frame| { let area = frame.area(); render(frame, area, &document.root); })?;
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
