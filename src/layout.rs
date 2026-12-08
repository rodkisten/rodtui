//! Recursive declarative layout backed by Ratatui's constraint solver.
use clap::Args;
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
    MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::{
    layout::Alignment,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{
        Block, BorderType, Borders, Clear, Gauge, List, ListItem, ListState, Padding, Paragraph,
        Row, Sparkline, Table, TableState, Tabs, Wrap,
    },
    Frame,
};
use serde::Deserialize;
use std::{io, path::PathBuf};

#[derive(Debug, Args)]
pub struct LayoutArgs {
    /// JSON/YAML document path, or '-' for stdin.
    #[arg(required_unless_present = "widget", conflicts_with = "widget")]
    file: Option<PathBuf>,
    /// Append a child as a JSON object (repeatable).
    #[arg(long, value_name = "JSON", requires = "widget", action = clap::ArgAction::Append)]
    child: Vec<String>,
    /// Append a widget as SIZE:JSON (repeatable).
    #[arg(long, value_name = "SIZE:JSON", action = clap::ArgAction::Append)]
    widget: Vec<String>,
    /// Root container direction.
    #[arg(long, default_value = "column", value_parser = ["row", "column"])]
    direction: String,
    /// Root gap in terminal cells.
    #[arg(long, default_value_t = 0)]
    gap: u16,
    /// Initial state as KEY=JSON (repeatable).
    #[arg(long = "state", value_name = "KEY=JSON")]
    initial_state: Vec<String>,
    /// Global event binding as JSON (repeatable).
    #[arg(long = "on", value_name = "JSON")]
    event_bindings: Vec<String>,
    /// Print the generated document instead of opening a terminal.
    #[arg(long)]
    print_config: bool,
    /// Validate the tree without opening a terminal.
    #[arg(long)]
    dry_run: bool,
    /// Use a compact inline viewport instead of fullscreen.
    #[arg(long)]
    inline: bool,
    #[arg(long, default_value_t = 20)]
    height: u16,
    /// Enable terminal mouse reporting in fullscreen mode.
    #[arg(long)]
    mouse: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u32,
    root: Node,
    #[serde(default)]
    state: std::collections::BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    bindings: Vec<crate::runtime::Binding>,
    #[serde(default)]
    actions: std::collections::BTreeMap<String, Action>,
}

/// Actions are data, never executable shell commands.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Modal {
        title: String,
        text: String,
    },
    Select {
        target: String,
        index: usize,
    },
    Message {
        text: String,
    },
    Confirm {
        title: String,
        text: String,
        accepted: String,
    },
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Size {
    Fixed { fixed: u16 },
    Percent { percent: u16 },
    Min { min: u16 },
    Max { max: u16 },
    Fill { fill: u16 },
}

impl Size {
    fn constraint(&self) -> Constraint {
        match *self {
            Self::Fixed { fixed: n } => Constraint::Length(n),
            Self::Percent { percent: n } => Constraint::Percentage(n),
            Self::Min { min: n } => Constraint::Min(n),
            Self::Max { max: n } => Constraint::Max(n),
            Self::Fill { fill: n } => Constraint::Fill(n),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Child {
    size: Size,
    #[serde(default)]
    visible: Option<Visibility>,
    node: Node,
}

// A literal or a state reference controls whether a child occupies layout space.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Visibility {
    Literal(bool),
    Reference(String),
}

impl Child {
    fn is_visible(&self, state: &std::collections::BTreeMap<String, serde_json::Value>) -> bool {
        match &self.visible {
            None => true,
            Some(Visibility::Literal(value)) => *value,
            Some(Visibility::Reference(reference)) => bound_value(state, reference)
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
        }
    }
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
        if let Some(color) = self.fg.as_ref().and_then(|c| c.parse::<Color>().ok()) {
            style = style.fg(color);
        }
        if let Some(color) = self.bg.as_ref().and_then(|c| c.parse::<Color>().ok()) {
            style = style.bg(color);
        }
        if self.bold {
            style = style.add_modifier(Modifier::BOLD);
        }
        style
    }
    fn validate(&self) -> io::Result<()> {
        for color in [&self.fg, &self.bg].into_iter().flatten() {
            color
                .parse::<Color>()
                .map_err(|_| io::Error::other(format!("invalid layout color {color:?}")))?;
        }
        Ok(())
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Border {
    #[default]
    Plain,
    Rounded,
    Double,
    Thick,
    None,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// Each container owns its children; rendering borrows the tree without cloning.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Node {
    Row {
        children: Vec<Child>,
        #[serde(default)]
        gap: u16,
    },
    Column {
        children: Vec<Child>,
        #[serde(default)]
        gap: u16,
    },
    Panel {
        title: String,
        child: Box<Node>,
        #[serde(default)]
        padding: u16,
        #[serde(default)]
        border: Border,
        #[serde(default)]
        style: Paint,
    },
    Text {
        text: String,
        #[serde(default)]
        bind: Option<String>,
        #[serde(default)]
        align: Align,
        #[serde(default)]
        style: Paint,
    },
    Progress {
        #[serde(default)]
        percent: u16,
        #[serde(default)]
        bind: Option<String>,
        label: Option<String>,
        #[serde(default)]
        hide_label: bool,
        #[serde(default)]
        style: Paint,
    },
    Sparkline {
        data: Vec<u64>,
        #[serde(default)]
        style: Paint,
    },
    List {
        items: Vec<String>,
        id: Option<String>,
        #[serde(default)]
        style: Paint,
        #[serde(default)]
        on: std::collections::BTreeMap<String, Vec<crate::runtime::Action>>,
    },
    Table {
        headers: Vec<String>,
        id: Option<String>,
        rows: Vec<Vec<String>>,
        #[serde(default)]
        widths: Vec<Size>,
        #[serde(default)]
        details: Vec<String>,
        #[serde(default)]
        cell_styles: Vec<Vec<Paint>>,
        header_style: Option<Paint>,
        selection_style: Option<Paint>,
        #[serde(default)]
        style: Paint,
        #[serde(default)]
        on: std::collections::BTreeMap<String, Vec<crate::runtime::Action>>,
    },
    Tabs {
        titles: Vec<String>,
        id: Option<String>,
        #[serde(default)]
        selected: usize,
        #[serde(default)]
        style: Paint,
        #[serde(default)]
        on: std::collections::BTreeMap<String, Vec<crate::runtime::Action>>,
    },
    Status {
        label: String,
        state: StatusKind,
    },
    Details {
        source: String,
        #[serde(default)]
        style: Paint,
    },
    View {
        source: String,
        pages: Vec<Node>,
    },
    Button {
        id: String,
        label: String,
        #[serde(default)]
        variant: ButtonVariant,
        #[serde(default)]
        disabled: bool,
        #[serde(default)]
        style: Paint,
        #[serde(default)]
        on: std::collections::BTreeMap<String, Vec<crate::runtime::Action>>,
    },
    Spacer,
    Divider,
}

/// Semantic button variants keep focus independent from the palette.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ButtonVariant {
    Primary,
    #[default]
    Secondary,
    Outline,
    Ghost,
    Destructive,
}

/// Semantic status colors are independent of the surrounding panel foreground.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum StatusKind {
    Success,
    Warning,
    Error,
    Info,
    Neutral,
}

// Normalize local handlers into the same ordered dispatcher used by global bindings.
fn collect_bindings(node: &Node, bindings: &mut Vec<crate::runtime::Binding>) -> io::Result<()> {
    let local = match node {
        Node::Row { children, .. } | Node::Column { children, .. } => {
            for child in children {
                collect_bindings(&child.node, bindings)?;
            }
            None
        }
        Node::Panel { child, .. } => {
            collect_bindings(child, bindings)?;
            None
        }
        Node::View { pages, .. } => {
            for page in pages {
                collect_bindings(page, bindings)?;
            }
            None
        }
        Node::List { id, on, .. } | Node::Table { id, on, .. } | Node::Tabs { id, on, .. } => {
            Some((id.as_deref(), on))
        }
        Node::Button { id, on, .. } => Some((Some(id.as_str()), on)),
        _ => None,
    };
    if let Some((id, on)) = local {
        if on.is_empty() {
            return Ok(());
        }
        let id = id
            .filter(|id| !id.trim().is_empty())
            .ok_or_else(|| io::Error::other("widget with local bindings requires an id"))?;
        for (event, actions) in on {
            if !matches!(event.as_str(), "focus" | "blur" | "change" | "activate") {
                return Err(io::Error::other(format!(
                    "unknown local event {event:?}; use focus, blur, change or activate"
                )));
            }
            bindings.push(crate::runtime::Binding {
                on: format!("widget.{event}"),
                source: Some(id.into()),
                actions: actions.clone(),
            });
        }
    }
    Ok(())
}

fn validate(node: &Node, depth: usize) -> io::Result<()> {
    if depth > 32 {
        return Err(io::Error::other("layout nesting exceeds 32 levels"));
    }
    match node {
        Node::Row { children, .. } | Node::Column { children, .. } => {
            for child in children {
                if matches!(child.size, Size::Percent { percent: n } if n > 100)
                    || matches!(child.size, Size::Fill { fill: 0 })
                {
                    return Err(io::Error::other(
                        "layout percent must be <=100 and fill must be positive",
                    ));
                }
                if let Some(Visibility::Reference(reference)) = &child.visible {
                    if !reference.starts_with("$state.") || reference.len() <= 7 {
                        return Err(io::Error::other(
                            "visible requires a boolean or a $state.path reference",
                        ));
                    }
                }
                validate(&child.node, depth + 1)?;
            }
        }
        Node::Panel { child, style, .. } => {
            style.validate()?;
            validate(child, depth + 1)?;
        }
        Node::View { pages, .. } => {
            for page in pages {
                validate(page, depth + 1)?;
            }
        }
        Node::Button { label, style, .. } => {
            style.validate()?;
            if label.trim().is_empty() {
                return Err(io::Error::other("button label must not be empty"));
            }
        }
        Node::Text { style, .. } | Node::Sparkline { style, .. } | Node::List { style, .. } => {
            style.validate()?
        }
        Node::Progress { percent, style, .. } => {
            style.validate()?;
            if *percent > 100 {
                return Err(io::Error::other("progress percent must be <= 100"));
            }
        }
        Node::Table {
            headers,
            rows,
            widths,
            details,
            cell_styles,
            header_style,
            selection_style,
            style,
            ..
        } => {
            style.validate()?;
            // Optional styles follow the same shape as the table data.
            if !cell_styles.is_empty()
                && (cell_styles.len() != rows.len()
                    || cell_styles.iter().any(|row| row.len() != headers.len()))
            {
                return Err(io::Error::other("cell styles must match table dimensions"));
            }
            for paint in cell_styles
                .iter()
                .flatten()
                .chain(header_style.iter())
                .chain(selection_style.iter())
            {
                paint.validate()?;
            }
            if !details.is_empty() && details.len() != rows.len() {
                return Err(io::Error::other("table details must match row count"));
            }
            // Explicit constraints must match the schema; empty preserves legacy equal widths.
            if !widths.is_empty()
                && (widths.len() != headers.len()
                    || widths.iter().any(|size| {
                        matches!(size, Size::Percent { percent } if *percent > 100)
                            || matches!(size, Size::Fill { fill: 0 })
                    }))
            {
                return Err(io::Error::other(
                    "table widths must match headers and use valid constraints",
                ));
            }
            if headers.is_empty() || rows.iter().any(|row| row.len() != headers.len()) {
                return Err(io::Error::other(
                    "table requires headers and matching row widths",
                ));
            }
        }
        Node::Tabs {
            titles,
            selected,
            style,
            ..
        } => {
            style.validate()?;
            if *selected >= titles.len() {
                return Err(io::Error::other("tabs selected index is out of range"));
            }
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
    runtime_state: std::collections::BTreeMap<String, serde_json::Value>,
    selections: Vec<usize>,
    lengths: Vec<usize>,
    ids: std::collections::BTreeMap<String, usize>,
    values: Vec<Vec<String>>,
    activated: Option<String>,
    offsets: Vec<usize>,
    hits: Vec<Hit>,
    visible: Vec<usize>,
    modal: Option<(String, String)>,
    modal_scroll: u16,
    modal_max_scroll: u16,
    table_details: std::collections::BTreeMap<usize, Vec<String>>,
    confirmation: Option<String>,
    modal_buttons: Vec<(Rect, bool)>,
    buttons: std::collections::BTreeSet<usize>,
}

/// A hit region is rebuilt from the actual rendered viewport each frame.
#[derive(Debug)]
struct Hit {
    index: usize,
    area: Rect,
    offset: usize,
    header: u16,
    row_heights: Vec<usize>,
}

impl Interaction {
    fn mouse(&mut self, event: MouseEvent) {
        let Some(hit) = self.hits.iter().find(|hit| {
            event.column >= hit.area.x
                && event.column < hit.area.right()
                && event.row >= hit.area.y
                && event.row < hit.area.bottom()
        }) else {
            return;
        };
        self.focus = hit.index;
        match event.kind {
            MouseEventKind::ScrollUp => self.key(KeyCode::Up),
            MouseEventKind::ScrollDown => self.key(KeyCode::Down),
            MouseEventKind::Down(MouseButton::Left) => {
                let Some(mut row) = event
                    .row
                    .checked_sub(hit.area.y.saturating_add(hit.header))
                    .map(usize::from)
                else {
                    return;
                };
                for (index, height) in hit.row_heights.iter().enumerate().skip(hit.offset) {
                    if row < *height {
                        self.selections[self.focus] = index;
                        break;
                    }
                    row -= height;
                }
            }
            _ => {}
        }
    }

    fn collect(&mut self, node: &Node) -> io::Result<()> {
        match node {
            Node::Row { children, .. } | Node::Column { children, .. } => {
                for child in children {
                    self.collect(&child.node)?;
                }
            }
            Node::Panel { child, .. } => self.collect(child)?,
            Node::View { pages, .. } => {
                for page in pages {
                    self.collect(page)?;
                }
            }
            Node::Button {
                id,
                label,
                disabled,
                ..
            } => {
                if !disabled {
                    self.buttons.insert(self.lengths.len());
                    self.register(&Some(id.clone()), vec![label.clone()], 0)?;
                }
            }
            Node::List { items, id, .. } => self.register(id, items.clone(), 0)?,
            Node::Table {
                rows, id, details, ..
            } => {
                let index = self.lengths.len();
                self.register(id, rows.iter().map(|row| row.join(" · ")).collect(), 0)?;
                if !details.is_empty() {
                    self.table_details.insert(index, details.clone());
                }
            }
            Node::Tabs {
                titles,
                selected,
                id,
                ..
            } => self.register(id, titles.clone(), *selected)?,
            _ => {}
        }
        Ok(())
    }
    /// Register an optional stable identifier before allocating runtime selection.
    fn register(
        &mut self,
        id: &Option<String>,
        values: Vec<String>,
        selected: usize,
    ) -> io::Result<()> {
        if let Some(id) = id {
            if id.trim().is_empty() || values.is_empty() || self.ids.contains_key(id) {
                return Err(io::Error::other(format!(
                    "widget id {id:?} must be unique, nonempty and refer to a nonempty widget"
                )));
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
        self.values
            .get(index)?
            .get(self.selections[index])
            .map(String::as_str)
    }
    fn validate_sources(&self, node: &Node) -> io::Result<()> {
        match node {
            Node::Row { children, .. } | Node::Column { children, .. } => {
                for child in children {
                    self.validate_sources(&child.node)?;
                }
            }
            Node::Panel { child, .. } => self.validate_sources(child)?,
            Node::View { source, pages } => {
                let index = self
                    .ids
                    .get(source)
                    .ok_or_else(|| io::Error::other(format!("unknown view source {source:?}")))?;
                if pages.len() != self.lengths[*index] {
                    return Err(io::Error::other(
                        "view page count must match source item count",
                    ));
                }
                for page in pages {
                    self.validate_sources(page)?;
                }
            }
            Node::Details { source, style } => {
                style.validate()?;
                if !self.ids.contains_key(source) {
                    return Err(io::Error::other(format!(
                        "unknown details source {source:?}"
                    )));
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn push(&mut self, len: usize, selected: usize) {
        if len > 0 {
            self.lengths.push(len);
            self.selections.push(selected);
            self.offsets.push(0);
        }
    }
    /// Count all focusable descendants, including hidden pages, to keep their
    /// runtime indices stable when the active page changes.
    fn count(node: &Node) -> usize {
        match node {
            Node::Row { children, .. } | Node::Column { children, .. } => {
                children.iter().map(|child| Self::count(&child.node)).sum()
            }
            Node::Panel { child, .. } => Self::count(child),
            Node::View { pages, .. } => pages.iter().map(Self::count).sum(),
            Node::Button { disabled, .. } => usize::from(!disabled),
            Node::List { items, .. } => usize::from(!items.is_empty()),
            Node::Table { rows, .. } => usize::from(!rows.is_empty()),
            Node::Tabs { titles, .. } => usize::from(!titles.is_empty()),
            _ => 0,
        }
    }
    fn cycle(&mut self, backwards: bool) {
        if self.visible.is_empty() {
            return;
        }
        let len = self.visible.len();
        let position = self
            .visible
            .iter()
            .position(|index| *index == self.focus)
            .unwrap_or(0);
        self.focus = self.visible[if backwards {
            (position + len - 1) % len
        } else {
            (position + 1) % len
        }];
    }
    /// Resolve an action by the focused widget's stable identifier.
    fn activate(&mut self, actions: &std::collections::BTreeMap<String, Action>) {
        self.key(KeyCode::Enter);
        let Some(action) = self
            .ids
            .iter()
            .find(|(_, index)| **index == self.focus)
            .and_then(|(id, _)| actions.get(id))
        else {
            // Row details are declarative data; explicit widget actions take precedence.
            if let Some(text) = self
                .table_details
                .get(&self.focus)
                .and_then(|rows| rows.get(self.selections[self.focus]))
            {
                self.modal = Some(("Scenario details".into(), text.clone()));
            }
            return;
        };
        match action {
            Action::Modal { title, text } => self.modal = Some((title.clone(), text.clone())),
            Action::Select { target, index } => {
                if let Some(target) = self.ids.get(target) {
                    self.selections[*target] = *index;
                }
            }
            Action::Message { text } => self.activated = Some(text.clone()),
            Action::Confirm {
                title,
                text,
                accepted,
            } => {
                self.modal = Some((title.clone(), text.clone()));
                self.confirmation = Some(accepted.clone());
            }
        }
    }
    fn validate_actions(
        &self,
        actions: &std::collections::BTreeMap<String, Action>,
    ) -> io::Result<()> {
        for (source, action) in actions {
            if !self.ids.contains_key(source) {
                return Err(io::Error::other(format!(
                    "unknown action source {source:?}"
                )));
            }
            if let Action::Select { target, index } = action {
                let target = self
                    .ids
                    .get(target)
                    .ok_or_else(|| io::Error::other("unknown action target"))?;
                if *index >= self.lengths[*target] {
                    return Err(io::Error::other("action selection index out of range"));
                }
            }
        }
        Ok(())
    }
    fn key(&mut self, key: KeyCode) {
        let count = self.lengths.len();
        if count == 0 {
            return;
        }
        match key {
            KeyCode::Tab | KeyCode::Char(']') => self.cycle(false),
            KeyCode::BackTab | KeyCode::Char('[') => self.cycle(true),
            KeyCode::Up | KeyCode::Left => {
                self.selections[self.focus] = self.selections[self.focus].saturating_sub(1)
            }
            KeyCode::Down | KeyCode::Right => {
                self.selections[self.focus] = self.selections[self.focus]
                    .saturating_add(1)
                    .min(self.lengths[self.focus] - 1)
            }
            KeyCode::Enter => {
                self.activated = self
                    .values
                    .get(self.focus)
                    .and_then(|v| v.get(self.selections[self.focus]))
                    .cloned()
            }
            KeyCode::Home => self.selections[self.focus] = 0,
            KeyCode::End => self.selections[self.focus] = self.lengths[self.focus] - 1,
            _ => {}
        }
    }
    fn selection(&mut self, cursor: &mut usize, len: usize) -> (Option<usize>, Style) {
        if len == 0 {
            return (None, Style::default());
        }
        let index = *cursor;
        *cursor += 1;
        self.visible.push(index);
        let highlight = if index == self.focus {
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::REVERSED)
        } else {
            Style::default().add_modifier(Modifier::UNDERLINED)
        };
        (self.selections.get(index).copied(), highlight)
    }
}

/// Ratatui recalculates constraints on each frame, including terminal resize.
// Borrow a nested value from the live store without copying the document.
fn bound_value<'a>(
    state: &'a std::collections::BTreeMap<String, serde_json::Value>,
    reference: &str,
) -> Option<&'a serde_json::Value> {
    let mut path = reference.strip_prefix("$state.")?.split('.');
    let mut value = state.get(path.next()?)?;
    for segment in path {
        value = if value.is_array() {
            value.get(segment.parse::<usize>().ok()?)?
        } else {
            value.get(segment)?
        };
    }
    Some(value)
}

fn render(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &Node,
    inherited: Style,
    interaction: &mut Interaction,
    cursor: &mut usize,
) {
    // Visit even zero-sized regions so focus indices remain stable on resize.
    match node {
        Node::Row { children, gap } | Node::Column { children, gap } => {
            if children.is_empty() {
                return;
            }
            let direction = if matches!(node, Node::Row { .. }) {
                Direction::Horizontal
            } else {
                Direction::Vertical
            };
            // Compute visibility before rendering, preserving preorder IDs for hidden children.
            let visible = children
                .iter()
                .map(|child| child.is_visible(&interaction.runtime_state))
                .collect::<Vec<_>>();
            let constraints = children
                .iter()
                .zip(&visible)
                .filter(|(_, show)| **show)
                .map(|(child, _)| child.size.constraint())
                .collect::<Vec<_>>();
            if constraints.is_empty() {
                *cursor += children
                    .iter()
                    .map(|child| Interaction::count(&child.node))
                    .sum::<usize>();
                return;
            }
            let regions = Layout::default()
                .direction(direction)
                .spacing(*gap)
                .constraints(constraints)
                .split(area);
            let mut regions = regions.iter();
            for (child, show) in children.iter().zip(visible) {
                if show {
                    if let Some(region) = regions.next() {
                        render(frame, *region, &child.node, inherited, interaction, cursor);
                    }
                } else {
                    *cursor += Interaction::count(&child.node);
                }
            }
        }
        Node::Panel {
            title,
            child,
            padding,
            border,
            style,
        } => {
            let paint = style.apply(inherited);
            let borders = if matches!(border, Border::None) {
                Borders::NONE
            } else {
                Borders::ALL
            };
            let border_type = match border {
                Border::Rounded => BorderType::Rounded,
                Border::Double => BorderType::Double,
                Border::Thick => BorderType::Thick,
                _ => BorderType::Plain,
            };
            let block = Block::default()
                .title(title.as_str())
                .borders(borders)
                .border_type(border_type)
                .padding(Padding::uniform(*padding))
                .style(paint);
            let inner = block.inner(area);
            frame.render_widget(block, area);
            render(frame, inner, child, paint, interaction, cursor);
        }
        Node::Text {
            text,
            bind,
            align,
            style,
        } => {
            let rendered = bind
                .as_deref()
                .and_then(|key| bound_value(&interaction.runtime_state, key))
                .map(|value| {
                    value
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| value.to_string())
                });
            let text = rendered.as_deref().unwrap_or(text.as_str());
            let alignment = match align {
                Align::Left => Alignment::Left,
                Align::Center => Alignment::Center,
                Align::Right => Alignment::Right,
            };
            frame.render_widget(
                Paragraph::new(text)
                    .style(style.apply(inherited))
                    .alignment(alignment)
                    .wrap(Wrap { trim: false }),
                area,
            );
        }
        Node::Divider => frame.render_widget(
            Paragraph::new("─".repeat(usize::from(area.width))).style(inherited),
            area,
        ),
        Node::Progress {
            percent,
            bind,
            label,
            hide_label,
            style,
        } => {
            let percent = bind
                .as_deref()
                .and_then(|key| bound_value(&interaction.runtime_state, key))
                .and_then(serde_json::Value::as_u64)
                .map(|value| value.min(100) as u16)
                .unwrap_or(*percent);
            // An explicit empty label keeps the gauge free of overlapping text.
            let label = if *hide_label {
                String::new()
            } else {
                label.clone().unwrap_or_else(|| format!("{percent}%"))
            };
            frame.render_widget(
                Gauge::default()
                    .percent(percent)
                    .label(label)
                    .gauge_style(style.apply(inherited)),
                area,
            );
        }
        Node::Sparkline { data, style } => {
            frame.render_widget(
                Sparkline::default()
                    .data(data)
                    .style(style.apply(inherited)),
                area,
            );
        }
        Node::List { items, style, .. } => {
            // Borrow strings from the document rather than cloning the entire list.
            let heights = items
                .iter()
                .map(|item| item.lines().count().max(1))
                .collect::<Vec<_>>();
            let items = items
                .iter()
                .map(|item| ListItem::new(item.as_str()))
                .collect::<Vec<_>>();
            let index = *cursor;
            let (selected, highlight) = interaction.selection(cursor, items.len());
            let mut state = ListState::default()
                .with_selected(selected)
                .with_offset(interaction.offsets.get(index).copied().unwrap_or(0));
            frame.render_stateful_widget(
                List::new(items)
                    .style(style.apply(inherited))
                    .highlight_style(highlight)
                    .highlight_symbol("› "),
                area,
                &mut state,
            );
            if selected.is_some() {
                interaction.offsets[index] = state.offset();
                interaction.hits.push(Hit {
                    index,
                    area,
                    offset: state.offset(),
                    header: 0,
                    row_heights: heights,
                });
            }
        }
        Node::Table {
            headers,
            rows,
            widths,
            cell_styles,
            header_style,
            selection_style,
            style,
            ..
        } => {
            // Reuse the layout constraint model rather than inventing a table-only sizing API.
            let widths = if widths.is_empty() {
                vec![Constraint::Fill(1); headers.len()]
            } else {
                widths.iter().map(Size::constraint).collect()
            };
            let header = Row::new(headers.iter().map(String::as_str)).style(
                header_style
                    .as_ref()
                    .map(|p| p.apply(Style::default()))
                    .unwrap_or_else(|| Style::default().add_modifier(Modifier::BOLD)),
            );
            let (selected, highlight) = interaction.selection(cursor, rows.len());
            let index = (*cursor).saturating_sub(1);
            let heights = vec![1; rows.len()];
            let mut state = TableState::default()
                .with_selected(selected)
                .with_offset(interaction.offsets.get(index).copied().unwrap_or(0));
            // Preserve per-cell semantic colors when a custom selection background is used.
            let highlight = selection_style
                .as_ref()
                .map(|p| p.apply(Style::default()))
                .unwrap_or(highlight);
            let rows = rows.iter().enumerate().map(|(i, row)| {
                Row::new(row.iter().enumerate().map(|(j, value)| {
                    let cell = ratatui::widgets::Cell::from(value.as_str());
                    match cell_styles.get(i).and_then(|styles| styles.get(j)) {
                        Some(paint) => cell.style(paint.apply(Style::default())),
                        None => cell,
                    }
                }))
            });
            frame.render_stateful_widget(
                Table::new(rows, widths)
                    .header(header)
                    .style(style.apply(inherited))
                    .row_highlight_style(highlight)
                    .highlight_symbol("› "),
                area,
                &mut state,
            );
            if selected.is_some() {
                interaction.offsets[index] = state.offset();
                interaction.hits.push(Hit {
                    index,
                    area,
                    offset: state.offset(),
                    header: 1,
                    row_heights: heights,
                });
            }
        }
        Node::Tabs {
            titles,
            selected,
            style,
            ..
        } => {
            let (active, highlight) = interaction.selection(cursor, titles.len());
            frame.render_widget(
                Tabs::new(titles.iter().map(String::as_str).collect::<Vec<_>>())
                    .select(active.unwrap_or(*selected))
                    .style(style.apply(inherited))
                    .highlight_style(highlight),
                area,
            );
        }
        Node::Status { label, state } => {
            let (symbol, color) = match state {
                StatusKind::Success => ("✓", Color::Rgb(166, 227, 161)),
                StatusKind::Warning => ("◉", Color::Yellow),
                StatusKind::Error => ("✖", Color::Red),
                StatusKind::Info => ("●", Color::Cyan),
                StatusKind::Neutral => ("○", Color::Gray),
            };
            frame.render_widget(
                Paragraph::new(format!("{symbol} {label}")).style(inherited.fg(color)),
                area,
            );
        }
        Node::Details { source, style } => frame.render_widget(
            Paragraph::new(interaction.details(source).unwrap_or(""))
                .style(style.apply(inherited))
                .wrap(Wrap { trim: false }),
            area,
        ),
        Node::View { source, pages } => {
            let active = interaction
                .ids
                .get(source)
                .map(|index| interaction.selections[*index])
                .unwrap_or(0);
            for (index, page) in pages.iter().enumerate() {
                if index == active {
                    render(frame, area, page, inherited, interaction, cursor);
                } else {
                    *cursor += Interaction::count(page);
                }
            }
        }
        Node::Button {
            label,
            disabled,
            style,
            variant,
            ..
        } => {
            let index = *cursor;
            let (fg, bg) = match variant {
                ButtonVariant::Primary => (Color::Black, Color::Cyan),
                ButtonVariant::Secondary => (Color::White, Color::DarkGray),
                ButtonVariant::Outline | ButtonVariant::Ghost => (Color::White, Color::Reset),
                ButtonVariant::Destructive => (Color::White, Color::Red),
            };
            let mut paint = style.apply(inherited.fg(fg).bg(bg));
            if *disabled {
                paint = paint.add_modifier(Modifier::DIM);
            } else {
                interaction.selection(cursor, 1);
                interaction.hits.push(Hit {
                    index,
                    area,
                    offset: 0,
                    header: 0,
                    row_heights: vec![usize::from(area.height)],
                });
                if interaction.focus == index {
                    paint = paint.add_modifier(Modifier::BOLD | Modifier::REVERSED);
                }
            }
            let label = if matches!(variant, ButtonVariant::Outline) {
                format!("[ {label} ]")
            } else {
                format!(" {label} ")
            };
            frame.render_widget(
                Paragraph::new(label)
                    .alignment(Alignment::Center)
                    .style(paint),
                area,
            );
        }
        Node::Spacer => {}
    }
}

/// Mouse reporting must be disabled even when rendering or input fails.
struct MouseGuard(bool);
impl Drop for MouseGuard {
    fn drop(&mut self) {
        if self.0 {
            let _ = crossterm::execute!(io::stderr(), DisableMouseCapture);
        }
    }
}

/// Assemble a document from shell arguments before entering the shared runtime.
/// JSON fragments preserve every widget property without duplicating the schema in Clap.
fn compose(args: &LayoutArgs) -> io::Result<serde_json::Value> {
    use serde_json::{json, Value};
    let parse = |input: &str| serde_json::from_str::<Value>(input).map_err(io::Error::other);
    let mut children = Vec::new();
    for widget in &args.widget {
        let (size, node) = widget.split_once(':').ok_or_else(|| {
            io::Error::other(
                "--widget expects SIZE:JSON, e.g. 3:{\"type\":\"text\",\"text\":\"Hello\"}",
            )
        })?;
        let constraint = if let Some(n) = size.strip_suffix('%') {
            json!({"percent": n.parse::<u16>().map_err(io::Error::other)?})
        } else if let Some(n) = size.strip_suffix('*') {
            json!({"fill": if n.is_empty() { 1 } else { n.parse::<u16>().map_err(io::Error::other)? }})
        } else {
            json!({"fixed": size.parse::<u16>().map_err(io::Error::other)?})
        };
        children.push(json!({"size": constraint, "node": parse(node)?}));
    }
    for child in &args.child {
        children.push(parse(child)?);
    }
    let mut state = serde_json::Map::new();
    for entry in &args.initial_state {
        let (key, value) = entry
            .split_once('=')
            .ok_or_else(|| io::Error::other("--state expects KEY=JSON"))?;
        if key.is_empty() {
            return Err(io::Error::other("--state key cannot be empty"));
        }
        state.insert(key.into(), parse(value)?);
    }
    let bindings = args
        .event_bindings
        .iter()
        .map(|value| parse(value))
        .collect::<io::Result<Vec<_>>>()?;
    Ok(
        json!({"version":1,"state":state,"bindings":bindings,"root":{"type":args.direction,"gap":args.gap,"children":children}}),
    )
}

pub fn run(args: &LayoutArgs) -> io::Result<i32> {
    let generated = if args.file.is_none() {
        Some(compose(args)?)
    } else {
        None
    };
    let document: Document = if let Some(value) = &generated {
        serde_json::from_value(value.clone()).map_err(io::Error::other)?
    } else {
        let file = args
            .file
            .as_ref()
            .ok_or_else(|| io::Error::other("missing layout file"))?;
        if !args.initial_state.is_empty()
            || !args.event_bindings.is_empty()
            || !args.child.is_empty()
            || args.print_config
        {
            return Err(io::Error::other(
                "composition flags require --widget rather than a layout file",
            ));
        }
        let bytes = crate::catalog::read_source(file)?;
        crate::config::decode(&bytes, Some(file))?
    };
    if document.version != 1 {
        return Err(io::Error::other("unsupported layout version; expected 1"));
    }
    validate(&document.root, 0)?;
    let mut interaction = Interaction::default();
    interaction.collect(&document.root)?;
    interaction.validate_sources(&document.root)?;
    interaction.validate_actions(&document.actions)?;
    let mut bindings = document.bindings.clone();
    collect_bindings(&document.root, &mut bindings)?;
    let mut runtime_state = document.state.clone();
    crate::runtime::dispatch(
        &mut runtime_state,
        &bindings,
        "app.start",
        "runtime",
        serde_json::Value::Null,
    )?;
    if args.print_config {
        println!(
            "{}",
            serde_json::to_string_pretty(&generated).map_err(io::Error::other)?
        );
        return Ok(0);
    }
    if args.dry_run {
        return Ok(0);
    }
    let height = args
        .height
        .max(1)
        .min(crossterm::terminal::size()?.1.max(1));
    let mut session = crate::terminal_session::TerminalSession::new(
        !args.inline,
        height,
        "layout requires a terminal",
    )?;
    session.terminal.hide_cursor()?;
    let mouse_guard = MouseGuard(args.mouse && !args.inline);
    if mouse_guard.0 {
        crossterm::execute!(io::stderr(), EnableMouseCapture)?;
    }
    loop {
        interaction.runtime_state.clone_from(&runtime_state);
        interaction.hits.clear();
        interaction.visible.clear();
        session.terminal.draw(|frame| {
            let area = frame.area();
            let regions = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Fill(1), Constraint::Length(1)])
                .split(area);
            render(
                frame,
                regions[0],
                &document.root,
                Style::default(),
                &mut interaction,
                &mut 0,
            );
            if !interaction.visible.contains(&interaction.focus) {
                if let Some(first) = interaction.visible.first() {
                    interaction.focus = *first;
                }
            }
            let hint = if interaction.table_details.contains_key(&interaction.focus) {
                "↑↓ Select · Enter / Tap Details · Esc Exit".to_owned()
            } else if interaction.visible.is_empty() {
                "Esc Exit".to_owned()
            } else {
                format!(
                    "Focus {}/{} · {}",
                    interaction
                        .visible
                        .iter()
                        .position(|i| *i == interaction.focus)
                        .unwrap_or(0)
                        + 1,
                    interaction.visible.len(),
                    interaction
                        .activated
                        .as_deref()
                        .unwrap_or("Tab / [ ] Switch · Enter Activate")
                )
            };
            let hint = if bindings.is_empty() {
                hint
            } else {
                format!("{hint} · {} state keys", runtime_state.len())
            };
            frame.render_widget(
                Paragraph::new(hint).style(Style::default().fg(Color::Cyan)),
                regions[1],
            );
            interaction.modal_buttons.clear();
            if let Some((title, text)) = &interaction.modal {
                // Keep a margin on narrow terminals and size the dialog to its text.
                let width = area.width.saturating_sub(4).clamp(1, 54).min(area.width);
                let content_width = usize::from(width.saturating_sub(4).max(1));
                let lines = text
                    .lines()
                    .map(|line| {
                        unicode_width::UnicodeWidthStr::width(line)
                            .max(1)
                            .div_ceil(content_width)
                    })
                    .sum::<usize>();
                let height = u16::try_from(lines.saturating_add(6))
                    .unwrap_or(u16::MAX)
                    .min(area.height);
                let popup = Rect::new(
                    area.x + (area.width - width) / 2,
                    area.y + (area.height - height) / 2,
                    width,
                    height,
                );
                // Dim existing cells without erasing the underlying dashboard.
                frame
                    .buffer_mut()
                    .set_style(area, Style::default().add_modifier(Modifier::DIM));
                frame.render_widget(Clear, popup);
                let confirm = interaction.confirmation.is_some();
                let accent = if confirm { Color::Yellow } else { Color::Cyan };
                let block = Block::default()
                    .title(format!(" {title} "))
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(Style::default().fg(accent))
                    .padding(Padding::uniform(1))
                    .style(Style::default().bg(Color::Rgb(30, 30, 46)).fg(Color::White));
                let inner = block.inner(popup);
                frame.render_widget(block, popup);
                let regions = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Fill(1), Constraint::Length(1)])
                    .split(inner);
                interaction.modal_max_scroll = u16::try_from(lines)
                    .unwrap_or(u16::MAX)
                    .saturating_sub(regions[0].height);
                interaction.modal_scroll =
                    interaction.modal_scroll.min(interaction.modal_max_scroll);
                frame.render_widget(
                    Paragraph::new(text.as_str())
                        .wrap(Wrap { trim: false })
                        .scroll((interaction.modal_scroll, 0)),
                    regions[0],
                );
                let buttons = Layout::default()
                    .direction(Direction::Horizontal)
                    .spacing(1)
                    .constraints([Constraint::Fill(1), Constraint::Fill(1)])
                    .split(regions[1]);
                if confirm {
                    frame.render_widget(
                        Paragraph::new("Cancel [N]")
                            .alignment(Alignment::Center)
                            .style(Style::default().bg(Color::DarkGray).fg(Color::White)),
                        buttons[0],
                    );
                    frame.render_widget(
                        Paragraph::new("Confirm [Y]")
                            .alignment(Alignment::Center)
                            .style(Style::default().bg(Color::Yellow).fg(Color::Black)),
                        buttons[1],
                    );
                    interaction.modal_buttons.push((buttons[0], false));
                    interaction.modal_buttons.push((buttons[1], true));
                } else {
                    frame.render_widget(
                        Paragraph::new("Close [Esc]")
                            .alignment(Alignment::Center)
                            .style(Style::default().bg(Color::Cyan).fg(Color::Black)),
                        regions[1],
                    );
                    interaction.modal_buttons.push((regions[1], false));
                }
            }
        })?;
        let previous_focus = interaction.focus;
        let previous_selections = interaction.selections.clone();
        let event = event::read()?;
        let mut activated = false;
        if let Event::Mouse(mouse) = event {
            if interaction.modal.is_some() {
                match mouse.kind {
                    MouseEventKind::ScrollUp => {
                        interaction.modal_scroll = interaction.modal_scroll.saturating_sub(1)
                    }
                    MouseEventKind::ScrollDown => {
                        interaction.modal_scroll = interaction
                            .modal_scroll
                            .saturating_add(1)
                            .min(interaction.modal_max_scroll)
                    }
                    _ => {}
                }
                if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
                    let choice = interaction
                        .modal_buttons
                        .iter()
                        .find(|(rect, _)| {
                            mouse.column >= rect.x
                                && mouse.column < rect.right()
                                && mouse.row >= rect.y
                                && mouse.row < rect.bottom()
                        })
                        .map(|(_, accept)| *accept);
                    if let Some(accept) = choice {
                        if let Some(message) = interaction.confirmation.take() {
                            interaction.activated =
                                Some(if accept { message } else { "Cancelled".into() });
                        }
                        interaction.modal = None;
                        interaction.modal_scroll = 0;
                    }
                }
            } else {
                let button = interaction
                    .hits
                    .iter()
                    .find(|hit| {
                        interaction.buttons.contains(&hit.index)
                            && mouse.column >= hit.area.x
                            && mouse.column < hit.area.right()
                            && mouse.row >= hit.area.y
                            && mouse.row < hit.area.bottom()
                    })
                    .map(|hit| hit.index);
                // A tap on a detail-enabled table row activates that row, not the header or empty space.
                let detail_row = mouse.kind == MouseEventKind::Down(MouseButton::Left)
                    && interaction.hits.iter().any(|hit| {
                        interaction.table_details.contains_key(&hit.index)
                            && mouse.column >= hit.area.x
                            && mouse.column < hit.area.right()
                            && mouse.row >= hit.area.y.saturating_add(hit.header)
                            && mouse.row < hit.area.bottom()
                            && usize::from(mouse.row - hit.area.y - hit.header)
                                < hit.row_heights.len().saturating_sub(hit.offset)
                    });
                interaction.mouse(mouse);
                if detail_row {
                    interaction.activate(&document.actions);
                    activated = true;
                }
                if let Some(index) = button {
                    if mouse.kind == MouseEventKind::Down(MouseButton::Left) {
                        interaction.focus = index;
                        interaction.activate(&document.actions);
                        activated = true;
                    }
                }
            }
        }
        if let Event::Key(key) = event {
            if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) {
                if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
                    return Ok(130);
                }
                if interaction.modal.is_some() {
                    if interaction.confirmation.is_some() {
                        match key.code {
                            KeyCode::Char('y' | 'Y') => {
                                interaction.activated = interaction.confirmation.take();
                                interaction.modal = None;
                                interaction.modal_scroll = 0;
                            }
                            KeyCode::Esc | KeyCode::Char('n' | 'N') => {
                                interaction.confirmation = None;
                                interaction.modal = None;
                                interaction.modal_scroll = 0;
                                interaction.activated = Some("Cancelled".into());
                            }
                            _ => {}
                        }
                    } else {
                        match key.code {
                            KeyCode::Up => {
                                interaction.modal_scroll =
                                    interaction.modal_scroll.saturating_sub(1)
                            }
                            KeyCode::Down => {
                                interaction.modal_scroll = interaction
                                    .modal_scroll
                                    .saturating_add(1)
                                    .min(interaction.modal_max_scroll)
                            }
                            KeyCode::PageUp => {
                                interaction.modal_scroll =
                                    interaction.modal_scroll.saturating_sub(5)
                            }
                            KeyCode::PageDown => {
                                interaction.modal_scroll = interaction
                                    .modal_scroll
                                    .saturating_add(5)
                                    .min(interaction.modal_max_scroll)
                            }
                            KeyCode::Esc | KeyCode::Enter => {
                                interaction.modal = None;
                                interaction.modal_scroll = 0;
                            }
                            _ => {}
                        }
                    }
                    continue;
                }
                if key.code == KeyCode::Esc || key.code == KeyCode::Char('q') {
                    return Ok(0);
                }
                let code =
                    if key.code == KeyCode::Tab && key.modifiers.contains(KeyModifiers::SHIFT) {
                        KeyCode::BackTab
                    } else {
                        key.code
                    };
                if code == KeyCode::Enter
                    || (code == KeyCode::Char(' ')
                        && interaction.buttons.contains(&interaction.focus))
                {
                    interaction.activate(&document.actions);
                    activated = true;
                } else {
                    interaction.key(code);
                }
            }
        }
        // Stable widget IDs route terminal interactions to the shared runtime.
        for (id, index) in &interaction.ids {
            if *index == previous_focus && previous_focus != interaction.focus {
                crate::runtime::dispatch(
                    &mut runtime_state,
                    &bindings,
                    "widget.blur",
                    id,
                    serde_json::json!(interaction.selections[*index]),
                )?;
            }
            if *index == interaction.focus && activated {
                crate::runtime::dispatch(
                    &mut runtime_state,
                    &bindings,
                    "widget.activate",
                    id,
                    serde_json::json!(interaction.selections[*index]),
                )?;
            }
            if *index == interaction.focus && previous_focus != interaction.focus {
                crate::runtime::dispatch(
                    &mut runtime_state,
                    &bindings,
                    "widget.focus",
                    id,
                    serde_json::json!(interaction.selections[*index]),
                )?;
            }
            if previous_selections.get(*index) != interaction.selections.get(*index) {
                crate::runtime::dispatch(
                    &mut runtime_state,
                    &bindings,
                    "widget.change",
                    id,
                    serde_json::json!(interaction.selections[*index]),
                )?;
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
        state.visible = vec![0, 1];
        state.key(KeyCode::BackTab);
        assert_eq!(state.focus, 1);
        state.key(KeyCode::End);
        state.key(KeyCode::Down);
        assert_eq!(state.selections, vec![0, 1]);
        state.key(KeyCode::Tab);
        assert_eq!(state.focus, 0);
    }

    #[test]
    fn dispatches_validated_actions() {
        let mut state = Interaction::default();
        state
            .register(&Some("open".into()), vec!["Open".into()], 0)
            .unwrap();
        state
            .register(&Some("route".into()), vec!["One".into(), "Two".into()], 0)
            .unwrap();
        let mut actions = std::collections::BTreeMap::new();
        actions.insert(
            "open".into(),
            Action::Select {
                target: "route".into(),
                index: 1,
            },
        );
        state.validate_actions(&actions).unwrap();
        state.activate(&actions);
        assert_eq!(state.selections[1], 1);
        actions.insert(
            "open".into(),
            Action::Modal {
                title: "Hello".into(),
                text: "World".into(),
            },
        );
        state.activate(&actions);
        assert_eq!(state.modal.as_ref().unwrap().0, "Hello");
    }

    #[test]
    fn rejects_invalid_percent() {
        let node: Node = serde_json::from_str(
            r#"{"type":"row","children":[{"size":{"percent":101},"node":{"type":"spacer"}}]}"#,
        )
        .unwrap();
        assert!(validate(&node, 0).is_err());
    }
}

#[cfg(test)]
mod local_binding_tests {
    use super::*;

    #[test]
    fn local_handlers_work_in_both_formats() {
        let json: Document = serde_json::from_str(include_str!(
            "../examples/kitchen-sink/fixtures/local-bindings.json"
        ))
        .unwrap();
        let yaml: Document = serde_yaml_ng::from_str(include_str!(
            "../examples/kitchen-sink/fixtures/local-bindings.yaml"
        ))
        .unwrap();
        for document in [json, yaml] {
            let mut bindings = document.bindings;
            collect_bindings(&document.root, &mut bindings).unwrap();
            let mut state = document.state;
            crate::runtime::dispatch(
                &mut state,
                &bindings,
                "widget.activate",
                "projects",
                serde_json::Value::Null,
            )
            .unwrap();
            assert_eq!(state["progress"], 100);
            crate::runtime::dispatch(
                &mut state,
                &bindings,
                "widget.activate",
                "reset",
                serde_json::Value::Null,
            )
            .unwrap();
            assert_eq!(state["progress"], 0);
        }
    }
}

#[cfg(test)]
mod visibility_tests {
    use super::*;

    #[test]
    fn visibility_actions_preserve_tree_indices() {
        let json: Document = serde_json::from_str(include_str!(
            "../examples/kitchen-sink/fixtures/visibility.json"
        ))
        .unwrap();
        let yaml: Document = serde_yaml_ng::from_str(include_str!(
            "../examples/kitchen-sink/fixtures/visibility.yaml"
        ))
        .unwrap();
        for document in [json, yaml] {
            let mut bindings = document.bindings;
            collect_bindings(&document.root, &mut bindings).unwrap();
            let mut state = document.state;
            let Node::Column { children, .. } = &document.root else {
                panic!("expected column");
            };
            assert!(children[3].is_visible(&state));
            for (source, expected) in [("hide", false), ("show", true), ("toggle", false)] {
                crate::runtime::dispatch(
                    &mut state,
                    &bindings,
                    "widget.activate",
                    source,
                    serde_json::Value::Null,
                )
                .unwrap();
                assert_eq!(children[3].is_visible(&state), expected);
                assert_eq!(Interaction::count(&document.root), 4);
            }
        }
    }
}
