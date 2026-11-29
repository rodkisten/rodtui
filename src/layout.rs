//! Recursive declarative layout backed by Ratatui's constraint solver.
use clap::Args;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{Frame, layout::{Constraint, Direction, Layout, Rect}, style::{Color, Style, Modifier}, layout::Alignment, widgets::{Block, Borders, BorderType, Padding, Paragraph, Wrap, Gauge, Sparkline, List, ListItem, ListState, Table, TableState, Row, Tabs}};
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
    Progress { percent: u16, label: Option<String>, #[serde(default)] style: Paint },
    Sparkline { data: Vec<u64>, #[serde(default)] style: Paint },
    List { items: Vec<String>, id: Option<String>, #[serde(default)] style: Paint },
    Table { headers: Vec<String>, id: Option<String>, rows: Vec<Vec<String>>, #[serde(default)] style: Paint },
    Tabs { titles: Vec<String>, id: Option<String>, #[serde(default)] selected: usize, #[serde(default)] style: Paint },
    Status { label: String, state: StatusKind },
    Details { source: String, #[serde(default)] style: Paint },
    Spacer,
    Divider,
}

/// Semantic status colors are independent of the surrounding panel foreground.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StatusKind { Success, Warning, Error, Info, Neutral }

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
        Node::Text { style, .. } | Node::Sparkline { style, .. } | Node::List { style, .. } => style.validate()?,
        Node::Progress { percent, style, .. } => {
            style.validate()?;
            if *percent > 100 { return Err(io::Error::other("progress percent must be <= 100")); }
        }
        Node::Table { headers, rows, style, .. } => {
            style.validate()?;
            if headers.is_empty() || rows.iter().any(|row| row.len() != headers.len()) {
                return Err(io::Error::other("table requires headers and matching row widths"));
            }
        }
        Node::Tabs { titles, selected, style, .. } => {
            style.validate()?;
            if *selected >= titles.len() { return Err(io::Error::other("tabs selected index is out of range")); }
        }
        _ => {}
    }
    Ok(())
}

/// Runtime selections are separate from the immutable document. Preorder indices
/// remain stable on resize because traversal does not depend on geometry.
#[derive(Debug, Default)]
struct Interaction {
    focus: usize,
    selections: Vec<usize>,
    lengths: Vec<usize>,
    ids: std::collections::BTreeMap<String, usize>,
    values: Vec<Vec<String>>,
    activated: Option<String>,
}

impl Interaction {
    fn collect(&mut self, node: &Node) -> io::Result<()> {
        match node {
            Node::Row { children, .. } | Node::Column { children, .. } => {
                for child in children { self.collect(&child.node)?; }
            }
            Node::Panel { child, .. } => self.collect(child)?,
            Node::List { items, id, .. } => self.register(id, items.clone(), 0)?,
            Node::Table { rows, id, .. } => self.register(id, rows.iter().map(|row| row.join(" · ")).collect(), 0)?,
            Node::Tabs { titles, selected, id, .. } => self.register(id, titles.clone(), *selected)?,
            _ => {}
        }
        Ok(())
    }
    /// Register an optional stable identifier before allocating runtime selection.
    fn register(&mut self, id: &Option<String>, values: Vec<String>, selected: usize) -> io::Result<()> {
        if let Some(id) = id {
            if id.trim().is_empty() || values.is_empty() || self.ids.contains_key(id) {
                return Err(io::Error::other(format!("widget id {id:?} must be unique, nonempty and refer to a nonempty widget")));
            }
            self.ids.insert(id.clone(), self.lengths.len());
        }
        if !values.is_empty() {
            self.push(values.len(), selected);
            self.values.push(values);
        }
        Ok(())
    }
    fn details(&self, source: &str) -> Option<&str> {
        let index = *self.ids.get(source)?;
        self.values.get(index)?.get(self.selections[index]).map(String::as_str)
    }
    fn validate_sources(&self, node: &Node) -> io::Result<()> {
        match node {
            Node::Row { children, .. } | Node::Column { children, .. } => {
                for child in children { self.validate_sources(&child.node)?; }
            }
            Node::Panel { child, .. } => self.validate_sources(child)?,
            Node::Details { source, style } => {
                style.validate()?;
                if !self.ids.contains_key(source) { return Err(io::Error::other(format!("unknown details source {source:?}"))); }
            }
            _ => {}
        }
        Ok(())
    }
    fn push(&mut self, len: usize, selected: usize) {
        if len > 0 { self.lengths.push(len); self.selections.push(selected); }
    }
    fn key(&mut self, key: KeyCode) {
        let count = self.lengths.len();
        if count == 0 { return; }
        match key {
            KeyCode::Tab | KeyCode::Char(']') => self.focus = (self.focus + 1) % count,
            KeyCode::BackTab | KeyCode::Char('[') => self.focus = (self.focus + count - 1) % count,
            KeyCode::Up | KeyCode::Left => self.selections[self.focus] = self.selections[self.focus].saturating_sub(1),
            KeyCode::Down | KeyCode::Right => self.selections[self.focus] = self.selections[self.focus].saturating_add(1).min(self.lengths[self.focus] - 1),
            KeyCode::Enter => self.activated = self.values.get(self.focus).and_then(|v| v.get(self.selections[self.focus])).cloned(),
            KeyCode::Home => self.selections[self.focus] = 0,
            KeyCode::End => self.selections[self.focus] = self.lengths[self.focus] - 1,
            _ => {}
        }
    }
    fn selection(&self, cursor: &mut usize, len: usize) -> (Option<usize>, Style) {
        if len == 0 { return (None, Style::default()); }
        let index = *cursor;
        *cursor += 1;
        let highlight = if index == self.focus { Style::default().fg(Color::Cyan).add_modifier(Modifier::REVERSED) } else { Style::default().add_modifier(Modifier::UNDERLINED) };
        (self.selections.get(index).copied(), highlight)
    }
}

/// Ratatui recalculates constraints on each frame, including terminal resize.
fn render(frame: &mut Frame<'_>, area: Rect, node: &Node, inherited: Style, interaction: &Interaction, cursor: &mut usize) {
    // Visit even zero-sized regions so focus indices remain stable on resize.
    match node {
        Node::Row { children, gap } | Node::Column { children, gap } => {
            if children.is_empty() { return; }
            let direction = if matches!(node, Node::Row { .. }) { Direction::Horizontal } else { Direction::Vertical };
            let regions = Layout::default().direction(direction)
                .spacing(*gap).constraints(children.iter().map(|child| child.size.constraint()).collect::<Vec<_>>()).split(area);
            for (child, region) in children.iter().zip(regions.iter()) { render(frame, *region, &child.node, inherited, interaction, cursor); }
        }
        Node::Panel { title, child, padding, border, style } => {
            let paint = style.apply(inherited);
            let borders = if matches!(border, Border::None) { Borders::NONE } else { Borders::ALL };
            let border_type = match border { Border::Rounded => BorderType::Rounded, Border::Double => BorderType::Double, Border::Thick => BorderType::Thick, _ => BorderType::Plain };
            let block = Block::default().title(title.as_str()).borders(borders).border_type(border_type).padding(Padding::uniform(*padding)).style(paint);
            let inner = block.inner(area);
            frame.render_widget(block, area);
            render(frame, inner, child, paint, interaction, cursor);
        }
        Node::Text { text, align, style } => {
            let alignment = match align { Align::Left => Alignment::Left, Align::Center => Alignment::Center, Align::Right => Alignment::Right };
            frame.render_widget(Paragraph::new(text.as_str()).style(style.apply(inherited)).alignment(alignment).wrap(Wrap { trim: false }), area);
        }
        Node::Divider => frame.render_widget(Paragraph::new("─".repeat(usize::from(area.width))).style(inherited), area),
        Node::Progress { percent, label, style } => {
            let label = label.clone().unwrap_or_else(|| format!("{percent}%"));
            frame.render_widget(Gauge::default().percent(*percent).label(label).gauge_style(style.apply(inherited)), area);
        }
        Node::Sparkline { data, style } => {
            frame.render_widget(Sparkline::default().data(data).style(style.apply(inherited)), area);
        }
        Node::List { items, style, .. } => {
            // Borrow strings from the document rather than cloning the entire list.
            let items = items.iter().map(|item| ListItem::new(item.as_str())).collect::<Vec<_>>();
            let (selected, highlight) = interaction.selection(cursor, items.len());
            let mut state = ListState::default().with_selected(selected);
            frame.render_stateful_widget(List::new(items).style(style.apply(inherited)).highlight_style(highlight).highlight_symbol("› "), area, &mut state);
        }
        Node::Table { headers, rows, style } => {
            let widths = vec![Constraint::Fill(1); headers.len()];
            let header = Row::new(headers.iter().map(String::as_str)).style(Style::default().add_modifier(Modifier::BOLD));
            let (selected, highlight) = interaction.selection(cursor, rows.len());
            let mut state = TableState::default().with_selected(selected);
            let rows = rows.iter().map(|row| Row::new(row.iter().map(String::as_str)));
            frame.render_stateful_widget(Table::new(rows, widths).header(header).style(style.apply(inherited)).row_highlight_style(highlight).highlight_symbol("› "), area, &mut state);
        }
        Node::Tabs { titles, selected, style } => {
            let (active, highlight) = interaction.selection(cursor, titles.len());
            frame.render_widget(Tabs::new(titles.iter().map(String::as_str).collect::<Vec<_>>()).select(active.unwrap_or(*selected)).style(style.apply(inherited)).highlight_style(highlight), area);
        }
        Node::Status { label, state } => {
            let (symbol, color) = match state {
                StatusKind::Success => ("✓", Color::Green),
                StatusKind::Warning => ("◉", Color::Yellow),
                StatusKind::Error => ("✖", Color::Red),
                StatusKind::Info => ("●", Color::Cyan),
                StatusKind::Neutral => ("○", Color::Gray),
            };
            frame.render_widget(Paragraph::new(format!("{symbol} {label}")).style(inherited.fg(color)), area);
        }
        Node::Details { source, style } => frame.render_widget(Paragraph::new(interaction.details(source).unwrap_or("")).style(style.apply(inherited)).wrap(Wrap { trim: false }), area),
        Node::Spacer => {}
    }
}

pub fn run(args: &LayoutArgs) -> io::Result<i32> {
    let bytes = crate::catalog::read_source(&args.file)?;
    let document: Document = crate::config::decode(&bytes, Some(&args.file))?;
    if document.version != 1 { return Err(io::Error::other("unsupported layout version; expected 1")); }
    validate(&document.root, 0)?;
    let mut interaction = Interaction::default();
    interaction.collect(&document.root)?;
    interaction.validate_sources(&document.root)?;
    if args.dry_run { return Ok(0); }
    let height = args.height.max(1).min(crossterm::terminal::size()?.1.max(1));
    let mut session = crate::terminal_session::TerminalSession::new(!args.inline, height, "layout requires a terminal")?;
    session.terminal.hide_cursor()?;
    loop {
        session.terminal.draw(|frame| { let area = frame.area();
            let regions = Layout::default().direction(Direction::Vertical)
                .constraints([Constraint::Fill(1), Constraint::Length(1)]).split(area);
            render(frame, regions[0], &document.root, Style::default(), &interaction, &mut 0);
            let hint = if interaction.lengths.is_empty() { "Esc Exit".to_owned() } else {
                format!("Focus {}/{} · {}", interaction.focus + 1, interaction.lengths.len(), interaction.activated.as_deref().unwrap_or("Tab / [ ] Switch · Enter Activate"))
            };
            frame.render_widget(Paragraph::new(hint).style(Style::default().fg(Color::Cyan)), regions[1]); })?;
        if let Event::Key(key) = event::read()? {
            if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) {
                if key.code == KeyCode::Esc || key.code == KeyCode::Char('q') { return Ok(0); }
                if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) { return Ok(130); }
                let code = if key.code == KeyCode::Tab && key.modifiers.contains(KeyModifiers::SHIFT) { KeyCode::BackTab } else { key.code };
                interaction.key(code);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focus_wraps_and_selection_is_bounded() {
        let mut state = Interaction::default();
        state.push(3, 0);
        state.push(2, 0);
        state.key(KeyCode::BackTab);
        assert_eq!(state.focus, 1);
        state.key(KeyCode::End);
        state.key(KeyCode::Down);
        assert_eq!(state.selections, vec![0, 1]);
        state.key(KeyCode::Tab);
        assert_eq!(state.focus, 0);
    }

    #[test]
    fn rejects_invalid_percent() {
        let node: Node = serde_json::from_str(r#"{"type":"row","children":[{"size":{"percent":101},"node":{"type":"spacer"}}]}"#).unwrap();
        assert!(validate(&node, 0).is_err());
    }
}
