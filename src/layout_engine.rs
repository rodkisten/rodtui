//! Unified declarative layout solver and Ratatui widget renderer.
//!
//! Renders any [`AppDocument`] or [`ComponentSpec`] into a Ratatui [`Frame`],
//! supporting both deterministic static output (`TestBackend` snapshots and
//! `--static` pipelines) and interactive terminal sessions (`TerminalSession`).

use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind};
use ratatui::{
    backend::TestBackend,
    buffer::Buffer,
    layout::{Alignment, Constraint, Direction, Flex, Layout, Rect},
    style::{Color, Modifier, Style},
    symbols::{bar, scrollbar as scrollbar_symbols, Marker},
    text::{Line, Span, Text},
    widgets::{
        calendar::{CalendarEventStore, Monthly},
        canvas::{
            Canvas, Circle, FilledLine, Line as CanvasLine, Map, MapResolution, Points, Rectangle,
        },
        Axis, Bar, BarChart, BarGroup, Block, Borders, Cell, Chart, Clear, Dataset, Fill, Gauge,
        GraphType, HighlightSpacing, LegendPosition, LineGauge, List, ListDirection, ListItem,
        ListState, Paragraph, Row, Scrollbar, ScrollbarOrientation, ScrollbarState, Sparkline,
        Table, TableState, Tabs, TitlePosition, Wrap,
    },
    Frame, Terminal,
};
use serde_json::Value;
use unicode_width::UnicodeWidthStr;

use crate::{
    ir::{
        AppDocument, ComponentSpec, LayoutDirection, OverflowMode, SizeConstraint, VisibilitySpec,
    },
    style::{resolve_color, BorderStyleKind, ColorSupport, ResolvedStyle, ThemeName},
    terminal_session::TerminalSession,
};

/// Viewport sizing mode for rendering a declarative UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewportMode {
    #[default]
    Auto,
    Inline,
    Fixed(u16),
    Fullscreen,
}

impl ViewportMode {
    /// Parse `--viewport` values: `inline`, `fullscreen`, `auto`, or `fixed:N`.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let s = raw.trim().to_ascii_lowercase();
        if s == "auto" {
            return Ok(Self::Auto);
        }
        if s == "inline" {
            return Ok(Self::Inline);
        }
        if s == "fullscreen" {
            return Ok(Self::Fullscreen);
        }
        if let Some(n) = s.strip_prefix("fixed:") {
            let h = n
                .trim()
                .parse::<u16>()
                .map_err(|_| format!("invalid fixed viewport height in {raw:?}"))?;
            return Ok(Self::Fixed(h.max(1)));
        }
        Err(format!(
            "unknown viewport mode {raw:?}; expected inline, fixed:N, fullscreen, or auto"
        ))
    }
}

/// Interactive runtime state kept separate from the immutable [`AppDocument`].
#[derive(Debug, Default)]
pub struct UiRuntimeState {
    pub state: BTreeMap<String, Value>,
    pub computed: BTreeMap<String, Value>,
    pub focus: usize,
    pub selections: Vec<usize>,
    /// Whether a focusable currently has an active selection.
    ///
    /// Ratatui Tabs can be explicitly deselected with select(None). Other
    /// focusable widgets keep this true.
    pub selection_active: Vec<bool>,
    pub multi_selected: Vec<BTreeSet<usize>>,
    pub lengths: Vec<usize>,
    /// Widget kind for each focusable, used to route directional input.
    pub focus_kinds: Vec<String>,
    /// Maps a visual navigation delta to the logical item index for each focusable.
    ///
    /// Most widgets use +1 because logical and visual order match. A bottom-to-top
    /// List uses -1 because Ratatui reverses visual placement without reversing the
    /// underlying items.
    pub visual_step_signs: Vec<isize>,
    pub visible_focus_ids: Vec<usize>,
    pub id_to_focus: BTreeMap<String, usize>,
    pub widget_values: Vec<Vec<String>>,
    pub scroll_offsets: Vec<usize>,
    pub status_message: Option<String>,
}

impl UiRuntimeState {
    pub fn from_document(doc: &AppDocument) -> Self {
        let mut rt = Self {
            state: doc.state.clone(),
            ..Default::default()
        };
        rt.collect_focusables(&doc.root);
        rt
    }

    fn collect_focusables(&mut self, node: &ComponentSpec) {
        if is_focusable_kind(&node.kind) {
            let idx = self.lengths.len();
            let items = focusable_items(node);
            let len = items.len().max(1);
            let initial = node
                .props
                .get("selected")
                .and_then(Value::as_u64)
                .map(|v| (v as usize).min(len.saturating_sub(1)))
                .unwrap_or(0);
            if let Some(id) = &node.id {
                self.id_to_focus.insert(id.clone(), idx);
            }
            self.lengths.push(len);
            self.focus_kinds.push(node.kind.clone());
            self.selections.push(initial);
            self.selection_active.push(
                node.kind != "tabs"
                    || node
                        .props
                        .get("selected")
                        .is_none_or(|value| !value.is_null()),
            );

            // Keep keyboard navigation in visual screen order. Ratatui's
            // BottomToTop ListDirection reverses placement only, so Down must
            // decrement the logical item index and Up must increment it.
            let visual_step_sign =
                if matches!(node.kind.as_str(), "list" | "select" | "multi_select")
                    && node.props.get("direction").and_then(Value::as_str) == Some("bottom-to-top")
                {
                    -1
                } else {
                    1
                };
            self.visual_step_signs.push(visual_step_sign);

            self.multi_selected.push(BTreeSet::new());
            self.widget_values.push(items);
            self.scroll_offsets.push(0);
        }
        for slot in node.slots.values() {
            self.collect_focusables(slot);
        }
        for child in &node.children {
            self.collect_focusables(child);
        }
    }

    fn count_focusables(node: &ComponentSpec) -> usize {
        let own = usize::from(is_focusable_kind(&node.kind));
        let slots: usize = node.slots.values().map(|s| Self::count_focusables(s)).sum();
        let children: usize = node.children.iter().map(Self::count_focusables).sum();
        own + slots + children
    }

    pub fn cycle_focus(&mut self, backwards: bool) {
        if self.visible_focus_ids.is_empty() {
            return;
        }
        let len = self.visible_focus_ids.len();
        let pos = self
            .visible_focus_ids
            .iter()
            .position(|idx| *idx == self.focus)
            .unwrap_or(0);
        self.focus = self.visible_focus_ids[if backwards {
            (pos + len - 1) % len
        } else {
            (pos + 1) % len
        }];
    }

    pub fn move_selection(&mut self, delta: isize) -> bool {
        if self.lengths.is_empty() || self.focus >= self.lengths.len() {
            return false;
        }
        let len = self.lengths[self.focus];
        if len == 0 {
            return false;
        }
        let visual_step_sign = self.visual_step_signs.get(self.focus).copied().unwrap_or(1);
        let logical_delta = delta.saturating_mul(visual_step_sign);

        if !self
            .selection_active
            .get(self.focus)
            .copied()
            .unwrap_or(true)
        {
            let next = if logical_delta < 0 {
                len.saturating_sub(1)
            } else {
                0
            };
            self.selections[self.focus] = next;
            if let Some(active) = self.selection_active.get_mut(self.focus) {
                *active = true;
            }
            return true;
        }

        let current = self.selections[self.focus] as isize;
        let next = (current + logical_delta).clamp(0, (len - 1) as isize) as usize;
        self.selections[self.focus] = next;
        next != current as usize
    }

    /// Whether vertical arrows belong to the focused widget instead of page scrolling.
    pub fn focus_uses_vertical_navigation(&self) -> bool {
        self.focus_kinds.get(self.focus).is_some_and(|kind| {
            matches!(
                kind.as_str(),
                "list" | "table" | "select" | "multi_select" | "radio"
            )
        })
    }

    pub fn toggle_current_multi(&mut self) {
        if self.focus >= self.selections.len() {
            return;
        }
        let sel = self.selections[self.focus];
        let set = &mut self.multi_selected[self.focus];
        if !set.remove(&sel) {
            set.insert(sel);
        }
    }
}

fn is_focusable_kind(kind: &str) -> bool {
    matches!(
        kind,
        "list" | "table" | "tabs" | "select" | "multi_select" | "checkbox" | "radio" | "button"
    )
}

fn focusable_items(node: &ComponentSpec) -> Vec<String> {
    match node.kind.as_str() {
        "list" | "select" | "multi_select" | "radio" => node
            .props
            .get("items")
            .or_else(|| node.props.get("options"))
            .and_then(Value::as_array)
            .map(|arr| arr.iter().map(rich_value_plain_text).collect())
            .unwrap_or_default(),
        "table" => node
            .props
            .get("rows")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .map(|row| table_row_plain_cells(row).join(" · "))
                    .collect()
            })
            .unwrap_or_default(),
        "tabs" => node
            .props
            .get("titles")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().map(rich_line_plain_text).collect())
            .unwrap_or_default(),
        "checkbox" | "button" => vec![prop_str(node, "label").unwrap_or_default()],
        _ => Vec::new(),
    }
}

/// Render an [`AppDocument`] deterministically into a plain or ANSI string via `TestBackend`.
pub fn render_static(
    doc: &AppDocument,
    width: u16,
    height: u16,
    ansi: bool,
    support: ColorSupport,
) -> io::Result<String> {
    let w = width.max(1);
    let h = height.max(1);
    // Bound allocations before creating the in-memory terminal buffer.
    if u32::from(w) * u32::from(h) > 1_000_000 {
        return Err(io::Error::other(
            "static viewport exceeds one million cells",
        ));
    }
    let backend = TestBackend::new(w, h);
    let Ok(mut terminal) = Terminal::new(backend);
    let mut rt = UiRuntimeState::from_document(doc);
    let base_theme = doc.theme.unwrap_or_default();

    let Ok(_) = terminal.draw(|frame| {
        rt.visible_focus_ids.clear();
        let mut cursor = 0;
        render_component(
            frame,
            frame.area(),
            &doc.root,
            Style::default(),
            base_theme,
            support,
            &mut rt,
            &mut cursor,
        );
    });

    Ok(buffer_to_string(terminal.backend().buffer(), ansi))
}

/// Convert a Ratatui [`Buffer`] to a deterministic line-delimited string.
pub fn buffer_to_string(buffer: &Buffer, ansi: bool) -> String {
    let area = buffer.area();
    let mut lines = Vec::with_capacity(usize::from(area.height));
    for y in area.top()..area.bottom() {
        let mut line = String::new();
        let mut prev_style = Style::default();
        let mut styled = false;
        // Wide glyphs occupy multiple terminal cells. Ratatui stores the glyph
        // in its leading cell; emitting continuation cells adds unwanted columns.
        let mut skip = 0usize;
        for x in area.left()..area.right() {
            if skip > 0 {
                skip -= 1;
                continue;
            }
            let cell = &buffer[(x, y)];
            if ansi && cell.style() != prev_style {
                if styled {
                    line.push_str("\x1b[0m");
                }
                let seq = style_to_ansi(cell.style());
                if !seq.is_empty() {
                    line.push_str(&seq);
                    styled = true;
                } else {
                    styled = false;
                }
                prev_style = cell.style();
            }
            line.push_str(cell.symbol());
            skip = UnicodeWidthStr::width(cell.symbol()).saturating_sub(1);
        }
        if ansi && styled {
            line.push_str("\x1b[0m");
            lines.push(line);
        } else {
            lines.push(line.trim_end().to_owned());
        }
    }
    lines.join("\n")
}

fn style_to_ansi(style: Style) -> String {
    let mut codes = Vec::new();
    if style.add_modifier.contains(Modifier::BOLD) {
        codes.push("1".to_owned());
    }
    if style.add_modifier.contains(Modifier::DIM) {
        codes.push("2".to_owned());
    }
    if style.add_modifier.contains(Modifier::ITALIC) {
        codes.push("3".to_owned());
    }
    if style.add_modifier.contains(Modifier::UNDERLINED) {
        codes.push("4".to_owned());
    }
    if style.add_modifier.contains(Modifier::REVERSED) {
        codes.push("7".to_owned());
    }
    if let Some(fg) = style.fg {
        if let Some(code) = color_to_sgr(fg, true) {
            codes.push(code);
        }
    }
    if let Some(bg) = style.bg {
        if let Some(code) = color_to_sgr(bg, false) {
            codes.push(code);
        }
    }
    if codes.is_empty() {
        String::new()
    } else {
        format!("\x1b[{}m", codes.join(";"))
    }
}

fn color_to_sgr(color: Color, fg: bool) -> Option<String> {
    let base = if fg { 30 } else { 40 };
    let bright = if fg { 90 } else { 100 };
    match color {
        Color::Reset => None,
        Color::Black => Some(base.to_string()),
        Color::Red => Some((base + 1).to_string()),
        Color::Green => Some((base + 2).to_string()),
        Color::Yellow => Some((base + 3).to_string()),
        Color::Blue => Some((base + 4).to_string()),
        Color::Magenta => Some((base + 5).to_string()),
        Color::Cyan => Some((base + 6).to_string()),
        Color::Gray => Some((base + 7).to_string()),
        Color::DarkGray => Some(bright.to_string()),
        Color::LightRed => Some((bright + 1).to_string()),
        Color::LightGreen => Some((bright + 2).to_string()),
        Color::LightYellow => Some((bright + 3).to_string()),
        Color::LightBlue => Some((bright + 4).to_string()),
        Color::LightMagenta => Some((bright + 5).to_string()),
        Color::LightCyan => Some((bright + 6).to_string()),
        Color::White => Some((bright + 7).to_string()),
        Color::Indexed(i) => Some(format!("{};5;{i}", if fg { 38 } else { 48 })),
        Color::Rgb(r, g, b) => Some(format!("{};2;{r};{g};{b}", if fg { 38 } else { 48 })),
    }
}

// Keep overflow policy shared by measurement and the native Paragraph renderer.
fn rich_style_from_value(value: &Value, resolved: &ResolvedStyle, support: ColorSupport) -> Style {
    let mut style = Style::default();
    let object = value.as_object();

    if let Some(color) = object
        .and_then(|object| object.get("fg").or_else(|| object.get("color")))
        .and_then(Value::as_str)
        .and_then(|raw| resolve_color(raw, resolved.theme, support).ok())
    {
        style = style.fg(color);
    }
    if let Some(color) = object
        .and_then(|object| object.get("bg"))
        .and_then(Value::as_str)
        .and_then(|raw| resolve_color(raw, resolved.theme, support).ok())
    {
        style = style.bg(color);
    }

    for (key, modifier) in [
        ("bold", Modifier::BOLD),
        ("dim", Modifier::DIM),
        ("italic", Modifier::ITALIC),
        ("underline", Modifier::UNDERLINED),
        ("slow_blink", Modifier::SLOW_BLINK),
        ("rapid_blink", Modifier::RAPID_BLINK),
        ("reverse", Modifier::REVERSED),
        ("hidden", Modifier::HIDDEN),
        ("crossed_out", Modifier::CROSSED_OUT),
    ] {
        if object
            .and_then(|object| object.get(key))
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            style = style.add_modifier(modifier);
        }
    }
    style
}

fn rich_span_from_value(
    value: &Value,
    resolved: &ResolvedStyle,
    support: ColorSupport,
) -> Span<'static> {
    if let Some(text) = value.as_str() {
        return Span::raw(text.to_owned());
    }

    let text = value
        .get("text")
        .or_else(|| value.get("content"))
        .map(value_to_string)
        .unwrap_or_default();
    Span::styled(text, rich_style_from_value(value, resolved, support))
}

fn rich_line_from_value(
    value: &Value,
    resolved: &ResolvedStyle,
    support: ColorSupport,
) -> Line<'static> {
    if let Some(text) = value.as_str() {
        return Line::from(text.to_owned());
    }

    let spans = value
        .get("spans")
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .map(|span| rich_span_from_value(span, resolved, support))
                .collect::<Vec<_>>()
        })
        .unwrap_or_else(|| vec![rich_span_from_value(value, resolved, support)]);

    let mut line = Line::from(spans).style(rich_style_from_value(value, resolved, support));
    line = match value.get("alignment").and_then(Value::as_str) {
        Some("center") => line.centered(),
        Some("right") => line.right_aligned(),
        _ => line.left_aligned(),
    };
    line
}

fn rich_line_plain_text(value: &Value) -> String {
    if let Some(text) = value.as_str() {
        return text.to_owned();
    }
    if let Some(spans) = value.get("spans").and_then(Value::as_array) {
        return spans
            .iter()
            .map(|span| {
                span.as_str().map(str::to_owned).unwrap_or_else(|| {
                    span.get("text")
                        .or_else(|| span.get("content"))
                        .map(value_to_string)
                        .unwrap_or_default()
                })
            })
            .collect();
    }
    value
        .get("text")
        .or_else(|| value.get("content"))
        .map(value_to_string)
        .unwrap_or_default()
}

fn rich_value_plain_text(value: &Value) -> String {
    if let Some(lines) = value.get("lines").and_then(Value::as_array) {
        return lines
            .iter()
            .map(rich_line_plain_text)
            .collect::<Vec<_>>()
            .join("\n");
    }
    rich_line_plain_text(value)
}

fn rich_text_from_value(
    value: &Value,
    resolved: &ResolvedStyle,
    support: ColorSupport,
) -> Text<'static> {
    if let Some(lines) = value.get("lines").and_then(Value::as_array) {
        return Text::from(
            lines
                .iter()
                .map(|line| rich_line_from_value(line, resolved, support))
                .collect::<Vec<_>>(),
        );
    }
    if value.get("spans").is_some() {
        return Text::from(rich_line_from_value(value, resolved, support));
    }
    Text::from(rich_value_plain_text(value))
}

fn table_row_cells(value: &Value) -> &[Value] {
    value
        .as_array()
        .or_else(|| value.get("cells").and_then(Value::as_array))
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

fn table_row_plain_cells(value: &Value) -> Vec<String> {
    let cells = table_row_cells(value);
    if cells.is_empty() {
        vec![rich_value_plain_text(value)]
    } else {
        cells.iter().map(rich_value_plain_text).collect()
    }
}

fn rich_table_cell(
    value: &Value,
    resolved: &ResolvedStyle,
    support: ColorSupport,
) -> Cell<'static> {
    Cell::from(rich_text_from_value(value, resolved, support))
        .style(rich_style_from_value(value, resolved, support))
}

fn rich_table_row(value: &Value, resolved: &ResolvedStyle, support: ColorSupport) -> Row<'static> {
    let cells = table_row_cells(value);
    let mut row = if cells.is_empty() {
        Row::new(vec![rich_table_cell(value, resolved, support)])
    } else {
        Row::new(
            cells
                .iter()
                .map(|cell| rich_table_cell(cell, resolved, support))
                .collect::<Vec<_>>(),
        )
    };

    row = row.style(rich_style_from_value(value, resolved, support));
    if let Some(height) = value
        .get("height")
        .and_then(Value::as_u64)
        .and_then(|height| u16::try_from(height).ok())
    {
        row = row.height(height.max(1));
    }
    if let Some(margin) = value
        .get("top_margin")
        .and_then(Value::as_u64)
        .and_then(|margin| u16::try_from(margin).ok())
    {
        row = row.top_margin(margin);
    }
    if let Some(margin) = value
        .get("bottom_margin")
        .and_then(Value::as_u64)
        .and_then(|margin| u16::try_from(margin).ok())
    {
        row = row.bottom_margin(margin);
    }
    row
}

fn block_title_position(value: Option<&str>) -> TitlePosition {
    match value {
        Some("bottom") => TitlePosition::Bottom,
        _ => TitlePosition::Top,
    }
}

fn text_wrap_enabled(node: &ComponentSpec, resolved: &ResolvedStyle) -> bool {
    if matches!(
        node.layout.overflow,
        Some(OverflowMode::Clip | OverflowMode::Ellipsis)
    ) {
        return false;
    }
    resolved
        .wrap
        .or_else(|| node.props.get("wrap").and_then(Value::as_bool))
        .unwrap_or(true)
}

// Measure logical rows without allocating a terminal-sized buffer.
// Wrapped text uses a cell-width estimate; Ratatui performs actual word wrapping.
fn text_intrinsic_rows(text: &str, width: u16, wrap: bool) -> u16 {
    let width = usize::from(width.max(1));
    let rows = text.split('\n').fold(0usize, |total, line| {
        let rows = if wrap {
            UnicodeWidthStr::width(line).max(1).div_ceil(width)
        } else {
            1
        };
        total.saturating_add(rows)
    });
    u16::try_from(rows).unwrap_or(u16::MAX).max(1)
}

/// Compute a conservative intrinsic height in terminal rows for inline viewports.
pub(crate) fn intrinsic_height(node: &ComponentSpec, width: u16) -> u16 {
    if let Some(SizeConstraint::Fixed(h)) = node.layout.height {
        return h.max(1);
    }
    let resolved = ResolvedStyle::resolve(
        &node.style,
        Style::default(),
        ThemeName::Default,
        ColorSupport::TrueColor,
    )
    .unwrap_or_else(|_| ResolvedStyle {
        style: Style::default(),
        border: BorderStyleKind::None,
        borders: Borders::NONE,
        border_style: Style::default(),
        border_title: None,
        title_align: Alignment::Left,
        padding: Default::default(),
        margin: Default::default(),
        align: Alignment::Left,
        gap_override: None,
        full_width: false,
        full_height: false,
        wrap: None,
        theme: ThemeName::Default.palette(),
    });
    let (pt, pr, pb, pl) = node.layout.padding.unwrap_or(resolved.padding).edges();
    let (mt, mr, mb, ml) = node.layout.margin.unwrap_or(resolved.margin).edges();
    let border_rows = if resolved.border != BorderStyleKind::None {
        u16::from(resolved.borders.intersects(Borders::TOP))
            + u16::from(resolved.borders.intersects(Borders::BOTTOM))
    } else {
        0
    };
    let chrome = pt
        .saturating_add(pb)
        .saturating_add(mt)
        .saturating_add(mb)
        .saturating_add(border_rows);
    // Measure actual horizontal chrome instead of assuming a fixed four cells.
    let border_cols = if resolved.border != BorderStyleKind::None {
        u16::from(resolved.borders.intersects(Borders::LEFT))
            + u16::from(resolved.borders.intersects(Borders::RIGHT))
    } else {
        0
    };
    let inner_w = width
        .saturating_sub(
            pl.saturating_add(pr)
                .saturating_add(ml)
                .saturating_add(mr)
                .saturating_add(border_cols),
        )
        .max(1);

    let content_h = match node.kind.as_str() {
        "text" => {
            let text = node
                .props
                .get("lines")
                .and_then(Value::as_array)
                .map(|lines| {
                    lines
                        .iter()
                        .map(rich_line_plain_text)
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_else(|| {
                    prop_str(node, "content")
                        .or_else(|| prop_str(node, "text"))
                        .unwrap_or_default()
                });
            // Clip and ellipsis consume one row per logical line, not per
            // visual-width chunk. Saturate before converting to terminal cells.
            text_intrinsic_rows(&text, inner_w, text_wrap_enabled(node, &resolved))
        }
        "gauge" | "line_gauge" | "separator" | "badge" | "status" | "spinner" | "button"
        | "checkbox" | "tabs" | "statusbar" | "keybindings" | "input" => 1,
        "alert" => {
            let msg = prop_str(node, "message").unwrap_or_default();
            if prop_str(node, "title").is_some() && !msg.is_empty() {
                2
            } else {
                1
            }
        }
        "radio" | "select" | "multi_select" | "list" => {
            let len = node
                .props
                .get("items")
                .or_else(|| node.props.get("options"))
                .and_then(Value::as_array)
                .map(|a| a.len())
                .unwrap_or(1);
            (len as u16).clamp(1, 10)
        }
        "table" => {
            let rows = node
                .props
                .get("rows")
                .and_then(Value::as_array)
                .map(|a| a.len())
                .unwrap_or(1);
            (rows as u16).saturating_add(2).clamp(3, 12)
        }
        "sparkline" => 3,
        "bar_chart" | "chart" | "canvas" => 10,
        "calendar" => 9,
        "column" | "block" => {
            let gap = resolved.gap_override.or(node.layout.gap).unwrap_or(0);
            let sum: u16 = node
                .children
                .iter()
                .map(|c| intrinsic_height(c, inner_w))
                .fold(0u16, |acc, h| acc.saturating_add(h));
            let gaps = gap.saturating_mul(node.children.len().saturating_sub(1) as u16);
            sum.saturating_add(gaps).max(1)
        }
        "row" | "split" | "center" | "stack" => node
            .children
            .iter()
            .map(|c| intrinsic_height(c, inner_w))
            .max()
            .unwrap_or(1),
        "grid" => {
            let gap = resolved.gap_override.or(node.layout.gap).unwrap_or(0);
            let row_gap = node.layout.row_gap.unwrap_or(gap);
            let gap = node.layout.column_gap.unwrap_or(gap);
            let cols = grid_columns(node, inner_w, gap);
            let cell_width =
                inner_w.saturating_sub(gap.saturating_mul((cols - 1) as u16)) / cols as u16;
            // Borrow each row of children; measuring does not clone the tree.
            let mut height = 0u16;
            for (index, row) in node.children.chunks(cols).enumerate() {
                if index > 0 {
                    height = height.saturating_add(row_gap);
                }
                // Fixed tracks define the viewport's natural height as well as rendering.
                let row_height = match &node.layout.auto_rows {
                    Some(SizeConstraint::Fixed(cells)) => *cells,
                    _ => row
                        .iter()
                        .map(|child| intrinsic_height(child, cell_width.max(1)))
                        .max()
                        .unwrap_or(1),
                };
                height = height.saturating_add(row_height);
            }
            height.max(1)
        }
        _ => 3,
    };

    let mut total = content_h.saturating_add(chrome);
    if let Some(min_h) = node.layout.min_height {
        total = total.max(min_h);
    }
    if let Some(max_h) = node.layout.max_height {
        total = total.min(max_h);
    }
    total.max(1)
}

/// Maximum number of cells allocated for the off-screen interactive page.
const MAX_INTERACTIVE_PAGE_CELLS: usize = 4_000_000;

fn max_page_scroll(content_height: u16, viewport_height: u16) -> u16 {
    content_height.saturating_sub(viewport_height.max(1))
}

fn move_page_scroll(scroll: &mut u16, delta: isize, max_scroll: u16) -> bool {
    let current = isize::try_from(*scroll).unwrap_or(isize::MAX);
    let max = isize::try_from(max_scroll).unwrap_or(isize::MAX);
    let next = current.saturating_add(delta).clamp(0, max) as u16;
    let changed = next != *scroll;
    *scroll = next;
    changed
}

fn set_page_scroll(scroll: &mut u16, value: u16, max_scroll: u16) {
    *scroll = value.min(max_scroll);
}

fn interactive_page_height(root: &ComponentSpec, width: u16, viewport_height: u16) -> u16 {
    let natural = intrinsic_height(root, width).max(viewport_height.max(1));
    let width = usize::from(width.max(1));
    let max_height = (MAX_INTERACTIVE_PAGE_CELLS / width)
        .max(usize::from(viewport_height.max(1)))
        .min(usize::from(u16::MAX));
    natural.min(u16::try_from(max_height).unwrap_or(u16::MAX))
}

fn render_interactive_page(
    doc: &AppDocument,
    width: u16,
    height: u16,
    support: ColorSupport,
    base_theme: ThemeName,
    rt: &mut UiRuntimeState,
) -> Buffer {
    let backend = TestBackend::new(width.max(1), height.max(1));

    // TestBackend is infallible in Ratatui 0.30.2, so Terminal::new and draw
    // return Result<_, !>. Keep the never type local instead of pretending it
    // can be converted into std::io::Error.
    let Ok(mut terminal) = Terminal::new(backend);
    let Ok(_) = terminal.draw(|frame| {
        rt.visible_focus_ids.clear();
        let mut cursor = 0;
        render_component(
            frame,
            frame.area(),
            &doc.root,
            Style::default(),
            base_theme,
            support,
            rt,
            &mut cursor,
        );
    });

    terminal.backend().buffer().clone()
}

fn copy_page_viewport(source: &Buffer, frame: &mut Frame<'_>, scroll_y: u16) {
    let source_area = source.area();
    let target_area = frame.area();
    let width = target_area.width.min(source_area.width);
    let target = frame.buffer_mut();

    for dy in 0..target_area.height {
        let source_y = source_area.y.saturating_add(scroll_y).saturating_add(dy);
        if source_y >= source_area.bottom() {
            break;
        }
        for dx in 0..width {
            let source_x = source_area.x.saturating_add(dx);
            let target_x = target_area.x.saturating_add(dx);
            let target_y = target_area.y.saturating_add(dy);
            target[(target_x, target_y)] = source[(source_x, source_y)].clone();
        }
    }
}

fn render_page_scrollbar(
    frame: &mut Frame<'_>,
    content_height: u16,
    scroll_y: u16,
    theme: ThemeName,
) {
    let area = frame.area();
    if content_height <= area.height || area.width == 0 || area.height < 2 {
        return;
    }
    let palette = theme.palette();
    let mut state = ScrollbarState::new(usize::from(content_height))
        .viewport_content_length(usize::from(area.height))
        .position(usize::from(scroll_y));
    let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .begin_symbol(None)
        .end_symbol(None)
        .track_symbol(Some("│"))
        .thumb_symbol("█")
        .track_style(Style::default().fg(palette.muted))
        .thumb_style(Style::default().fg(palette.primary));
    frame.render_stateful_widget(scrollbar, area, &mut state);
}

/// Run an [`AppDocument`] interactively in a scrollable terminal viewport.
pub fn run_interactive(doc: &AppDocument, viewport: ViewportMode) -> io::Result<i32> {
    let (term_w, term_h) = crossterm::terminal::size().unwrap_or((80, 24));
    let (fullscreen, inline_h) = match viewport {
        ViewportMode::Fullscreen => (true, term_h),
        ViewportMode::Fixed(h) => (false, h.min(term_h.max(1))),
        ViewportMode::Inline | ViewportMode::Auto => {
            let natural = intrinsic_height(&doc.root, term_w);
            (false, natural.min(term_h.max(1)))
        }
    };

    let mut session = TerminalSession::new(
        fullscreen,
        inline_h,
        "interactive rendering requires a controlling terminal; pass --static to render to stdout",
    )?;
    let support = ColorSupport::detect();
    let base_theme = doc.theme.unwrap_or_default();
    let mut rt = UiRuntimeState::from_document(doc);
    let mut page_scroll = 0u16;
    let mut selected_animation = doc.root.animation;
    let reduced_motion = std::env::var_os("RODTUI_REDUCED_MOTION").is_some();
    let mut native_effect = selected_animation
        .filter(|s| !reduced_motion && s.timing.duration_ms > 0)
        .map(crate::motion::native_effect);
    let mut previous_tick = std::time::Instant::now();

    loop {
        let (current_w, current_term_h) = crossterm::terminal::size().unwrap_or((term_w, term_h));
        let viewport_h = if fullscreen {
            current_term_h.max(1)
        } else {
            inline_h.min(current_term_h.max(1)).max(1)
        };
        let page_height = interactive_page_height(&doc.root, current_w, viewport_h);
        let max_scroll = max_page_scroll(page_height, viewport_h);
        page_scroll = page_scroll.min(max_scroll);

        let page =
            render_interactive_page(doc, current_w, page_height, support, base_theme, &mut rt);

        if !rt.visible_focus_ids.contains(&rt.focus) {
            if let Some(&first) = rt.visible_focus_ids.first() {
                rt.focus = first;
            }
        }

        let now = std::time::Instant::now();
        let delta = now.duration_since(previous_tick);
        previous_tick = now;
        session.terminal.draw(|frame| {
            copy_page_viewport(&page, frame, page_scroll);
            render_page_scrollbar(frame, page_height, page_scroll, base_theme);
            if let Some(effect) = native_effect.as_mut() {
                let area = frame.area();
                effect.process(delta, frame.buffer_mut(), area);
            }
        })?;
        if native_effect
            .as_ref()
            .is_some_and(|effect| !effect.running())
        {
            native_effect = None;
            continue;
        }
        if native_effect.is_some() && !event::poll(std::time::Duration::from_millis(33))? {
            continue;
        }
        match event::read()? {
            Event::Key(key) if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
                if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
                    return Ok(130);
                }
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => return Ok(0),
                    KeyCode::Char('r' | 'R' | '1' | '2' | '3' | '4' | '5' | '6')
                        if selected_animation.is_some() && !reduced_motion =>
                    {
                        if let Some(spec) = selected_animation.as_mut() {
                            spec.effect = match key.code {
                                KeyCode::Char('1') => crate::motion::Effect::Dissolve,
                                KeyCode::Char('2') => crate::motion::Effect::FadeIn,
                                KeyCode::Char('3') => crate::motion::Effect::Reveal,
                                KeyCode::Char('4') => crate::motion::Effect::SlideIn,
                                KeyCode::Char('5') => crate::motion::Effect::Parallel,
                                KeyCode::Char('6') => crate::motion::Effect::Sequence,
                                _ => spec.effect,
                            };
                            previous_tick = std::time::Instant::now();
                            native_effect = (spec.timing.duration_ms > 0)
                                .then(|| crate::motion::native_effect(*spec));
                        }
                    }
                    KeyCode::Tab => rt.cycle_focus(key.modifiers.contains(KeyModifiers::SHIFT)),
                    KeyCode::BackTab => rt.cycle_focus(true),
                    KeyCode::Up | KeyCode::Char('k') => {
                        if !rt.focus_uses_vertical_navigation() || !rt.move_selection(-1) {
                            move_page_scroll(&mut page_scroll, -1, max_scroll);
                        }
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        if !rt.focus_uses_vertical_navigation() || !rt.move_selection(1) {
                            move_page_scroll(&mut page_scroll, 1, max_scroll);
                        }
                    }
                    KeyCode::Left => {
                        rt.move_selection(-1);
                    }
                    KeyCode::Right => {
                        rt.move_selection(1);
                    }
                    KeyCode::PageUp => {
                        move_page_scroll(
                            &mut page_scroll,
                            -isize::try_from(viewport_h.saturating_sub(2).max(1)).unwrap_or(1),
                            max_scroll,
                        );
                    }
                    KeyCode::PageDown => {
                        move_page_scroll(
                            &mut page_scroll,
                            isize::try_from(viewport_h.saturating_sub(2).max(1)).unwrap_or(1),
                            max_scroll,
                        );
                    }
                    KeyCode::Home => set_page_scroll(&mut page_scroll, 0, max_scroll),
                    KeyCode::End => set_page_scroll(&mut page_scroll, max_scroll, max_scroll),
                    KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        move_page_scroll(
                            &mut page_scroll,
                            -isize::try_from((viewport_h / 2).max(1)).unwrap_or(1),
                            max_scroll,
                        );
                    }
                    KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        move_page_scroll(
                            &mut page_scroll,
                            isize::try_from((viewport_h / 2).max(1)).unwrap_or(1),
                            max_scroll,
                        );
                    }
                    KeyCode::Char(' ') => rt.toggle_current_multi(),
                    KeyCode::Enter => return Ok(0),
                    _ => {}
                }
            }
            Event::Mouse(mouse) => match mouse.kind {
                MouseEventKind::ScrollUp => {
                    move_page_scroll(&mut page_scroll, -3, max_scroll);
                }
                MouseEventKind::ScrollDown => {
                    move_page_scroll(&mut page_scroll, 3, max_scroll);
                }
                _ => {}
            },
            Event::Resize(_, _) => {}
            _ => {}
        }
    }
}
/// Apply margin and min/max clamping safely without underflow or out-of-bounds rects.
fn apply_box_constraints(area: Rect, node: &ComponentSpec, style: &ResolvedStyle) -> Rect {
    if area.width == 0 || area.height == 0 {
        return Rect::ZERO;
    }
    let margin = node.layout.margin.unwrap_or(style.margin);
    let (mt, mr, mb, ml) = margin.edges();
    let x = area.x.saturating_add(ml);
    let y = area.y.saturating_add(mt);
    let mut w = area.width.saturating_sub(ml.saturating_add(mr));
    let mut h = area.height.saturating_sub(mt.saturating_add(mb));
    if let Some(min_w) = node.layout.min_width {
        w = w
            .max(min_w)
            .min(area.width.saturating_sub(ml.saturating_add(mr)));
    }
    if let Some(max_w) = node.layout.max_width {
        w = w.min(max_w);
    }
    if let Some(min_h) = node.layout.min_height {
        h = h
            .max(min_h)
            .min(area.height.saturating_sub(mt.saturating_add(mb)));
    }
    if let Some(max_h) = node.layout.max_height {
        h = h.min(max_h);
    }
    if w == 0 || h == 0 || x >= area.right() || y >= area.bottom() {
        return Rect::ZERO;
    }
    Rect::new(x, y, w.min(area.right() - x), h.min(area.bottom() - y))
}

fn is_visible(node: &ComponentSpec, rt: &UiRuntimeState) -> bool {
    if let Some(when_expr) = &node.layout.when {
        if !eval_truthy(when_expr, rt) {
            return false;
        }
    }
    match &node.layout.visible {
        None => true,
        Some(VisibilitySpec::Literal(v)) => *v,
        Some(VisibilitySpec::Expression(expr)) => eval_truthy(expr, rt),
    }
}

fn eval_truthy(expr: &str, rt: &UiRuntimeState) -> bool {
    let trimmed = expr.trim();
    if let Some(neg) = trimmed.strip_prefix('!') {
        return !eval_truthy(neg, rt);
    }
    match resolve_state_ref(trimmed, rt) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Null) | None => false,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0),
        Some(Value::String(s)) => !s.is_empty() && s != "false",
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    }
}

/// Resolve `$state.path` or `$computed.path` references without cloning.
pub fn resolve_state_ref<'a>(reference: &str, rt: &'a UiRuntimeState) -> Option<&'a Value> {
    if let Some(path) = reference.strip_prefix("$state.") {
        return lookup_dot_map(&rt.state, path);
    }
    if let Some(path) = reference.strip_prefix("$computed.") {
        return lookup_dot_map(&rt.computed, path);
    }
    None
}

fn lookup_dot_map<'a>(root: &'a BTreeMap<String, Value>, path: &str) -> Option<&'a Value> {
    let mut parts = path.split('.');
    let mut current = root.get(parts.next()?)?;
    for seg in parts {
        current = if current.is_array() {
            current.get(seg.parse::<usize>().ok()?)?
        } else {
            current.get(seg)?
        };
    }
    Some(current)
}

#[allow(clippy::too_many_arguments)]
pub fn render_component(
    frame: &mut Frame<'_>,
    raw_area: Rect,
    node: &ComponentSpec,
    inherited: Style,
    base_theme: ThemeName,
    support: ColorSupport,
    rt: &mut UiRuntimeState,
    cursor: &mut usize,
) {
    if !is_visible(node, rt) {
        *cursor += UiRuntimeState::count_focusables(node);
        return;
    }
    let resolved = match ResolvedStyle::resolve(&node.style, inherited, base_theme, support) {
        Ok(s) => s,
        Err(_) => return,
    };
    let area = apply_box_constraints(raw_area, node, &resolved);
    if area.width == 0 || area.height == 0 {
        *cursor += UiRuntimeState::count_focusables(node);
        return;
    }

    // Wrap with Block chrome when border or padding is requested on any non-block component,
    // or when the component itself is `block`.
    let has_chrome = node.kind == "block"
        || resolved.border != BorderStyleKind::None
        || resolved.padding.edges() != (0, 0, 0, 0);

    let inner = if has_chrome && node.kind != "clear" && node.kind != "fill" {
        let mut block = Block::default()
            .style(resolved.style)
            .padding(resolved.padding.to_padding());
        if let Some(border_type) = resolved.border.to_ratatui() {
            block = block
                .borders(resolved.borders)
                .border_type(border_type)
                .border_style(resolved.border_style);
        }
        let title_style = Style::default()
            .fg(widget_color(node, "title_fg", &resolved, support)
                .unwrap_or(resolved.style.fg.unwrap_or(resolved.theme.foreground)))
            .bg(widget_color(node, "title_bg", &resolved, support).unwrap_or(Color::Reset));
        block = block
            .title_style(title_style)
            .title_position(block_title_position(
                node.props.get("title_position").and_then(Value::as_str),
            ));

        if let Some(title) = &resolved.border_title {
            block = block.title(Line::from(title.clone()).alignment(resolved.title_align));
        } else if let Some(title) = prop_str(node, "title") {
            if node.kind == "block" {
                block = block.title(Line::from(title).alignment(resolved.title_align));
            }
        }

        if let Some(titles) = node.props.get("titles").and_then(Value::as_array) {
            for title in titles {
                let line = rich_line_from_value(title, &resolved, support);
                block = match title.get("position").and_then(Value::as_str) {
                    Some("bottom") => block.title_bottom(line),
                    _ => block.title_top(line),
                };
            }
        }
        let inner_area = block.inner(area);
        frame.render_widget(block, area);
        inner_area
    } else {
        area
    };

    if inner.width == 0 || inner.height == 0 {
        *cursor += UiRuntimeState::count_focusables(node);
        return;
    }

    match node.kind.as_str() {
        "row" | "column" | "block" | "split" => {
            let dir = if node.kind == "row" {
                Direction::Horizontal
            } else if node.kind == "split" {
                node.layout
                    .direction
                    .map(Into::into)
                    .unwrap_or(Direction::Horizontal)
            } else {
                node.layout
                    .direction
                    .map(Into::into)
                    .unwrap_or(Direction::Vertical)
            };
            render_linear(
                frame,
                inner,
                node,
                dir,
                resolved.style,
                resolved.gap_override.or(node.layout.gap).unwrap_or(0),
                base_theme,
                support,
                rt,
                cursor,
            );
        }
        "center" => render_center(
            frame,
            inner,
            node,
            resolved.style,
            base_theme,
            support,
            rt,
            cursor,
        ),
        "grid" => render_grid(
            frame,
            inner,
            node,
            resolved.style,
            resolved.gap_override.or(node.layout.gap).unwrap_or(0),
            base_theme,
            support,
            rt,
            cursor,
        ),
        "stack" => {
            for child in &node.children {
                render_component(
                    frame,
                    inner,
                    child,
                    resolved.style,
                    base_theme,
                    support,
                    rt,
                    cursor,
                );
            }
        }
        "spacer" => {}
        "clear" => frame.render_widget(Clear, inner),
        "fill" => {
            let symbol = prop_str(node, "symbol").unwrap_or_else(|| " ".into());
            frame.render_widget(Fill::new(symbol).style(resolved.style), inner);
        }
        "separator" => {
            let vertical = matches!(node.layout.direction, Some(LayoutDirection::Column));
            let glyph = prop_str(node, "symbol").unwrap_or_else(|| {
                if vertical {
                    "│".into()
                } else {
                    "─".into()
                }
            });
            if vertical {
                let rows: Vec<Line> = (0..inner.height)
                    .map(|_| Line::from(glyph.as_str()))
                    .collect();
                frame.render_widget(Paragraph::new(rows).style(resolved.style), inner);
            } else {
                let text = glyph.repeat(usize::from(inner.width));
                frame.render_widget(Paragraph::new(text).style(resolved.style), inner);
            }
        }
        "text" => {
            let content = resolve_prop_text(node, "content", rt)
                .or_else(|| resolve_prop_text(node, "text", rt))
                .unwrap_or_default();
            let wrap_enabled = text_wrap_enabled(node, &resolved);

            let text = if let Some(lines) = node.props.get("lines").and_then(Value::as_array) {
                Text::from(
                    lines
                        .iter()
                        .map(|line| rich_line_from_value(line, &resolved, support))
                        .collect::<Vec<_>>(),
                )
            } else {
                let rendered_text = if matches!(node.layout.overflow, Some(OverflowMode::Ellipsis))
                {
                    // Each logical line has its own horizontal overflow boundary.
                    content
                        .split('\n')
                        .map(|line| truncate_to_width(line, usize::from(inner.width)))
                        .collect::<Vec<_>>()
                        .join("\n")
                } else {
                    content
                };
                Text::from(rendered_text)
            };

            let mut paragraph = Paragraph::new(text)
                .style(resolved.style)
                .alignment(resolved.align)
                .scroll((
                    node.props
                        .get("scroll_y")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                        .min(u64::from(u16::MAX)) as u16,
                    node.props
                        .get("scroll_x")
                        .and_then(Value::as_u64)
                        .unwrap_or(0)
                        .min(u64::from(u16::MAX)) as u16,
                ));
            if wrap_enabled {
                paragraph = paragraph.wrap(Wrap {
                    trim: node
                        .props
                        .get("wrap_trim")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                });
            }
            frame.render_widget(paragraph, inner);
        }
        "gauge" => render_gauge(frame, inner, node, &resolved, rt, support),
        "line_gauge" => render_line_gauge(frame, inner, node, &resolved, rt, support),
        "sparkline" => render_sparkline(frame, inner, node, &resolved, rt, support),
        "bar_chart" => render_bar_chart(frame, inner, node, &resolved, support),
        "chart" => render_chart(frame, inner, node, &resolved),
        "calendar" => render_calendar(frame, inner, node, &resolved),
        "canvas" => render_canvas(frame, inner, node, &resolved),
        "scrollbar" => render_scrollbar(frame, inner, node, &resolved),
        "list" | "select" | "multi_select" => {
            render_list(frame, inner, node, &resolved, rt, cursor)
        }
        "table" => render_table(frame, inner, node, &resolved, rt, cursor),
        "tabs" => render_tabs(frame, inner, node, &resolved, support, rt, cursor),
        "badge" => {
            let text = resolve_prop_text(node, "text", rt)
                .or_else(|| resolve_prop_text(node, "label", rt))
                .unwrap_or_default();
            let fg = resolved.style.fg.unwrap_or(resolved.theme.primary);
            let badge_style = Style::default()
                .fg(Color::Black)
                .bg(fg)
                .add_modifier(Modifier::BOLD);
            frame.render_widget(
                Paragraph::new(format!(" {text} ")).style(badge_style),
                inner,
            );
        }
        "status" => {
            let label = resolve_prop_text(node, "label", rt).unwrap_or_default();
            let kind = prop_str(node, "state").unwrap_or_else(|| "info".into());
            let (sym, color) = match kind.as_str() {
                "success" => ("✓", resolved.theme.success),
                "warning" => ("◉", resolved.theme.warning),
                "error" | "destructive" => ("✖", resolved.theme.destructive),
                "muted" | "neutral" => ("○", resolved.theme.muted),
                _ => ("●", resolved.theme.info),
            };
            frame.render_widget(
                Paragraph::new(format!("{sym} {label}")).style(resolved.style.fg(color)),
                inner,
            );
        }
        "alert" => {
            let title = resolve_prop_text(node, "title", rt);
            let msg = resolve_prop_text(node, "message", rt)
                .or_else(|| resolve_prop_text(node, "text", rt))
                .unwrap_or_default();
            let body = match title {
                Some(t) if !msg.is_empty() => format!("{t}\n{msg}"),
                Some(t) => t,
                None => msg,
            };
            frame.render_widget(
                Paragraph::new(body)
                    .style(resolved.style)
                    .wrap(Wrap { trim: false }),
                inner,
            );
        }
        "spinner" => {
            let frame_idx = node.props.get("frame").and_then(Value::as_u64).unwrap_or(0) as usize;
            const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
            let glyph = FRAMES[frame_idx % FRAMES.len()];
            let label = resolve_prop_text(node, "label", rt).unwrap_or_default();
            let text = if label.is_empty() {
                glyph.to_owned()
            } else {
                format!("{glyph} {label}")
            };
            frame.render_widget(
                Paragraph::new(text).style(resolved.style.fg(resolved.theme.primary)),
                inner,
            );
        }
        "checkbox" => {
            let label = resolve_prop_text(node, "label", rt).unwrap_or_default();
            let idx = *cursor;
            *cursor += 1;
            rt.visible_focus_ids.push(idx);
            let checked = rt.multi_selected.get(idx).is_some_and(|s| s.contains(&0))
                || node
                    .props
                    .get("checked")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
            let mark = if checked { "[x]" } else { "[ ]" };
            let style = if rt.focus == idx {
                resolved.style.add_modifier(Modifier::BOLD)
            } else {
                resolved.style
            };
            frame.render_widget(
                Paragraph::new(format!("{mark} {label}")).style(style),
                inner,
            );
        }
        "radio" => render_radio(frame, inner, node, &resolved, rt, cursor),
        "button" => {
            let label = resolve_prop_text(node, "label", rt).unwrap_or_default();
            let idx = *cursor;
            *cursor += 1;
            rt.visible_focus_ids.push(idx);
            let style = if rt.focus == idx {
                Style::default()
                    .fg(resolved.theme.selected_fg)
                    .bg(resolved.theme.selected_bg)
                    .add_modifier(Modifier::BOLD)
            } else {
                resolved.style
            };
            frame.render_widget(
                Paragraph::new(format!(" [ {label} ] "))
                    .alignment(Alignment::Center)
                    .style(style),
                inner,
            );
        }
        "statusbar" => render_statusbar(frame, inner, node, &resolved),
        "keybindings" => render_keybindings(frame, inner, node, &resolved),
        "dialog" => render_dialog(
            frame, inner, node, &resolved, base_theme, support, rt, cursor,
        ),
        "input" | "textarea" => render_text_input_box(frame, inner, node, &resolved, rt),
        "details" => {
            let src = prop_str(node, "source").unwrap_or_default();
            let text = rt
                .id_to_focus
                .get(&src)
                .and_then(|idx| {
                    let sel = rt.selections.get(*idx).copied().unwrap_or(0);
                    rt.widget_values.get(*idx).and_then(|v| v.get(sel))
                })
                .map(String::as_str)
                .unwrap_or("");
            frame.render_widget(
                Paragraph::new(text)
                    .style(resolved.style)
                    .wrap(Wrap { trim: false }),
                inner,
            );
        }
        "view" => {
            let src = prop_str(node, "source").unwrap_or_default();
            let active = rt
                .id_to_focus
                .get(&src)
                .and_then(|idx| rt.selections.get(*idx).copied())
                .unwrap_or(0);
            for (i, child) in node.children.iter().enumerate() {
                if i == active {
                    render_component(
                        frame,
                        inner,
                        child,
                        resolved.style,
                        base_theme,
                        support,
                        rt,
                        cursor,
                    );
                } else {
                    *cursor += UiRuntimeState::count_focusables(child);
                }
            }
        }
        _ => {
            // Fallback for choose/confirm/menu/command_palette rendered inside layouts.
            let title = prop_str(node, "title").unwrap_or_else(|| node.kind.clone());
            frame.render_widget(Paragraph::new(title).style(resolved.style), inner);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_linear(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    direction: Direction,
    inherited: Style,
    gap: u16,
    base_theme: ThemeName,
    support: ColorSupport,
    rt: &mut UiRuntimeState,
    cursor: &mut usize,
) {
    if node.children.is_empty() {
        return;
    }
    if direction == Direction::Horizontal
        && matches!(
            node.layout.flex_wrap,
            Some(crate::ir::FlexWrap::Wrap | crate::ir::FlexWrap::WrapReverse)
        )
    {
        render_wrapped_rows(
            frame, area, node, inherited, gap, base_theme, support, rt, cursor,
        );
        return;
    }
    let visible: Vec<bool> = node.children.iter().map(|c| is_visible(c, rt)).collect();
    let available = if direction == Direction::Horizontal {
        area.width
    } else {
        area.height
    };
    let mut constraints = Vec::new();
    // Explicit split sizes belong to original child indices, not visible positions.
    for (child_idx, (child, &show)) in node.children.iter().zip(&visible).enumerate() {
        if !show {
            continue;
        }
        let explicit = node
            .layout
            .sizes
            .get(child_idx)
            .or(if direction == Direction::Horizontal {
                child.layout.width.as_ref()
            } else {
                child.layout.height.as_ref()
            });
        let constraint = match explicit {
            Some(SizeConstraint::Auto) => {
                Constraint::Length(if direction == Direction::Horizontal {
                    intrinsic_width(child, available)
                } else {
                    intrinsic_height(child, area.width)
                })
            }
            Some(c) => c.to_ratatui(available),
            None if direction == Direction::Vertical && is_intrinsically_sized(child) => {
                Constraint::Length(intrinsic_height(child, area.width))
            }
            None => Constraint::Fill(1),
        };
        constraints.push(constraint);
    }
    if constraints.is_empty() {
        for child in &node.children {
            *cursor += UiRuntimeState::count_focusables(child);
        }
        return;
    }
    // Opt in only when a visible child declares a flex extension.
    let children: Vec<_> = node
        .children
        .iter()
        .zip(&visible)
        .filter_map(|(child, show)| show.then_some(child))
        .collect();
    let weighted = children.iter().any(|child| {
        child.layout.flex_grow.is_some()
            || child.layout.flex_shrink.is_some()
            || child.layout.flex_basis.is_some()
    });
    if weighted {
        let gaps = usize::from(gap).saturating_mul(children.len().saturating_sub(1));
        let budget = usize::from(available).saturating_sub(gaps) as u16;
        let items: Vec<_> = children
            .iter()
            .zip(&constraints)
            .map(|(child, native)| {
                let natural = if direction == Direction::Horizontal {
                    intrinsic_width(child, available)
                } else {
                    intrinsic_height(child, area.width)
                };
                let basis = match child.layout.flex_basis.as_ref() {
                    Some(SizeConstraint::Auto) => Constraint::Length(natural),
                    Some(size) => size.to_ratatui(budget),
                    None => *native,
                };
                let measured = Layout::default()
                    .direction(direction)
                    .flex(Flex::Start)
                    .constraints([basis])
                    .split(area)[0];
                let size = match basis {
                    Constraint::Fill(_) => natural,
                    _ if direction == Direction::Horizontal => measured.width,
                    _ => measured.height,
                };
                let (min, max) = if direction == Direction::Horizontal {
                    (child.layout.min_width, child.layout.max_width)
                } else {
                    (child.layout.min_height, child.layout.max_height)
                };
                let max = max.unwrap_or(budget).min(budget);
                let min = min.unwrap_or(0).min(max);
                let grow = child.layout.flex_grow.unwrap_or(match native {
                    Constraint::Fill(weight) => *weight,
                    _ => 0,
                });
                (
                    size.clamp(min, max),
                    min,
                    max,
                    grow,
                    child.layout.flex_shrink.unwrap_or(1),
                )
            })
            .collect();
        constraints = distribute_flex(&items, budget)
            .into_iter()
            .map(Constraint::Length)
            .collect();
    }
    let mut layout = Layout::default()
        .direction(direction)
        .spacing(gap)
        .constraints(constraints);
    if weighted {
        layout = layout.flex(Flex::Start);
    }
    if let Some(justify) = node.layout.justify {
        layout = layout.flex(justify.into());
    }
    let regions = layout.split(area);
    let mut region_iter = regions.iter();
    for (child, show) in node.children.iter().zip(visible) {
        if show {
            if let Some(region) = region_iter.next() {
                render_component(
                    frame,
                    cross_rect(*region, child, direction, node.layout.align_items),
                    child,
                    inherited,
                    base_theme,
                    support,
                    rt,
                    cursor,
                );
            }
        } else {
            *cursor += UiRuntimeState::count_focusables(child);
        }
    }
}

fn is_intrinsically_sized(node: &ComponentSpec) -> bool {
    matches!(
        node.kind.as_str(),
        "text"
            | "gauge"
            | "line_gauge"
            | "separator"
            | "badge"
            | "status"
            | "spinner"
            | "alert"
            | "button"
            | "checkbox"
            | "tabs"
            | "statusbar"
            | "keybindings"
            | "input"
            | "grid"
            | "list"
    )
}

#[allow(clippy::too_many_arguments)]
fn render_center(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    inherited: Style,
    base_theme: ThemeName,
    support: ColorSupport,
    rt: &mut UiRuntimeState,
    cursor: &mut usize,
) {
    let Some(first) = node.children.first() else {
        return;
    };
    let child_w = match &first.layout.width {
        Some(c) => c.to_ratatui(area.width),
        None => {
            let max_line = prop_str(first, "content")
                .or_else(|| prop_str(first, "text"))
                .map(|s| {
                    s.lines()
                        .map(UnicodeWidthStr::width)
                        .max()
                        .unwrap_or(1)
                        .min(usize::from(area.width)) as u16
                })
                .unwrap_or(area.width / 2)
                .max(1);
            Constraint::Length(max_line.min(area.width))
        }
    };
    let child_h = match &first.layout.height {
        Some(c) => c.to_ratatui(area.height),
        None => Constraint::Length(intrinsic_height(first, area.width).min(area.height)),
    };
    let [row] = Layout::vertical([child_h]).flex(Flex::Center).areas(area);
    let [centered] = Layout::horizontal([child_w]).flex(Flex::Center).areas(row);
    for (idx, child) in node.children.iter().enumerate() {
        if idx == 0 {
            render_component(
                frame, centered, child, inherited, base_theme, support, rt, cursor,
            );
        } else {
            *cursor += UiRuntimeState::count_focusables(child);
        }
    }
}

/// Share track selection between intrinsic measurement and rendering.
fn grid_columns(node: &ComponentSpec, width: u16, gap: u16) -> usize {
    if !node.layout.template_columns.is_empty() {
        return node.layout.template_columns.len();
    }
    let max = usize::from(node.layout.columns.unwrap_or(2).max(1));
    node.layout.min_column_width.map_or(max, |min| {
        ((usize::from(width) + usize::from(gap)) / (usize::from(min.max(1)) + usize::from(gap)))
            .clamp(1, max)
    })
}

// Keep the renderer signature consistent with the other recursive renderers.
#[allow(clippy::too_many_arguments)]
fn render_grid(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    inherited: Style,
    gap: u16,
    base_theme: ThemeName,
    support: ColorSupport,
    rt: &mut UiRuntimeState,
    cursor: &mut usize,
) {
    if node.children.is_empty() {
        return;
    }
    let row_gap = node.layout.row_gap.unwrap_or(gap);
    let gap = node.layout.column_gap.unwrap_or(gap);
    let col_constraints: Vec<Constraint> = if !node.layout.template_columns.is_empty() {
        node.layout
            .template_columns
            .iter()
            .map(|c| c.to_ratatui(area.width))
            .collect()
    } else {
        let cols = grid_columns(node, area.width, gap);
        vec![Constraint::Fill(1); cols]
    };
    let num_cols = col_constraints.len().max(1);
    let num_rows = node.children.len().div_ceil(num_cols);
    // Measure using actual column rectangles, including explicit templates.
    let columns = Layout::horizontal(col_constraints.clone())
        .spacing(gap)
        .split(area);
    let row_constraints = match &node.layout.auto_rows {
        Some(SizeConstraint::Auto) => node
            .children
            .chunks(num_cols)
            .map(|row| {
                Constraint::Length(
                    row.iter()
                        .zip(columns.iter())
                        .map(|(child, rect)| intrinsic_height(child, rect.width))
                        .max()
                        .unwrap_or(1),
                )
            })
            .collect(),
        Some(size) => vec![size.to_ratatui(area.height); num_rows],
        None => vec![Constraint::Fill(1); num_rows],
    };
    // Start alignment prevents fixed or intrinsic tracks stretching into spare space.
    let row_rects = Layout::vertical(row_constraints)
        .flex(ratatui::layout::Flex::Start)
        .spacing(row_gap)
        .split(area);

    let mut child_iter = node.children.iter();
    for row_rect in row_rects.iter() {
        let col_rects = Layout::horizontal(col_constraints.clone())
            .spacing(gap)
            .split(*row_rect);
        for cell_rect in col_rects.iter() {
            if let Some(child) = child_iter.next() {
                render_component(
                    frame, *cell_rect, child, inherited, base_theme, support, rt, cursor,
                );
            }
        }
    }
}

/// Resolve an optional widget-specific color without changing inherited styles.
fn widget_color(
    node: &ComponentSpec,
    key: &str,
    resolved: &ResolvedStyle,
    support: ColorSupport,
) -> Option<Color> {
    node.props
        .get(key)
        .and_then(Value::as_str)
        .and_then(|value| resolve_color(value, resolved.theme, support).ok())
}

fn render_gauge(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
    rt: &UiRuntimeState,
    support: ColorSupport,
) {
    let pct = resolve_gauge_percent(node, rt);

    if matches!(support, ColorSupport::NoColor) {
        let fallback = resolve_prop_text(node, "label", rt).unwrap_or_else(|| format!("{pct}%"));
        render_plain_gauge(frame, area, pct, &fallback);
        return;
    }

    let mut filled_style = node
        .props
        .get("filled_style")
        .map(|value| rich_style_from_value(value, resolved, support))
        .unwrap_or_default();
    filled_style = filled_style.fg(widget_color(node, "filled_color", resolved, support)
        .or(filled_style.fg)
        .unwrap_or(resolved.theme.primary));
    if let Some(color) = widget_color(node, "filled_bg", resolved, support) {
        filled_style = filled_style.bg(color);
    }

    let mut widget = Gauge::default()
        .style(resolved.style)
        .ratio(resolve_gauge_ratio(node, rt))
        .use_unicode(
            node.props
                .get("use_unicode")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        )
        .gauge_style(filled_style);

    if let Some(value) = node.props.get("label_rich") {
        widget = widget.label(rich_span_from_value(value, resolved, support));
    } else if let Some(label) =
        resolve_prop_text(node, "label", rt).filter(|label| !label.is_empty())
    {
        widget = widget.label(label);
    }

    frame.render_widget(widget, area);
}

fn render_line_gauge(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
    rt: &UiRuntimeState,
    support: ColorSupport,
) {
    let pct = resolve_gauge_percent(node, rt);
    let ratio = resolve_gauge_ratio(node, rt);

    if matches!(support, ColorSupport::NoColor) {
        let fallback = resolve_prop_text(node, "label", rt).unwrap_or_else(|| format!("{pct}%"));
        render_plain_gauge(frame, area, pct, &fallback);
        return;
    }

    let mut filled_style = node
        .props
        .get("filled_style")
        .map(|value| rich_style_from_value(value, resolved, support))
        .unwrap_or_default();
    filled_style = filled_style.fg(widget_color(node, "filled_color", resolved, support)
        .or(filled_style.fg)
        .unwrap_or(resolved.theme.primary));
    if let Some(color) = widget_color(node, "filled_bg", resolved, support) {
        filled_style = filled_style.bg(color);
    }

    let mut unfilled_style = node
        .props
        .get("unfilled_style")
        .map(|value| rich_style_from_value(value, resolved, support))
        .unwrap_or_default();
    if let Some(color) = widget_color(node, "unfilled_color", resolved, support) {
        unfilled_style = unfilled_style.fg(color);
    }
    if let Some(color) = widget_color(node, "unfilled_bg", resolved, support) {
        unfilled_style = unfilled_style.bg(color);
    }

    let mut widget = LineGauge::default()
        .style(resolved.style)
        .ratio(ratio)
        .filled_style(filled_style)
        .unfilled_style(unfilled_style);

    if let Some(value) = node.props.get("label_rich") {
        widget = widget.label(rich_line_from_value(value, resolved, support));
    } else if let Some(label) =
        resolve_prop_text(node, "label", rt).filter(|label| !label.is_empty())
    {
        widget = widget.label(label);
    }
    if let Some(symbol) = node.props.get("filled_symbol").and_then(Value::as_str) {
        widget = widget.filled_symbol(symbol);
    }
    if let Some(symbol) = node.props.get("unfilled_symbol").and_then(Value::as_str) {
        widget = widget.unfilled_symbol(symbol);
    }

    frame.render_widget(widget, area);
}

/// Use visible glyphs rather than background colors in monochrome snapshots.
fn render_plain_gauge(frame: &mut Frame<'_>, area: Rect, pct: u16, label: &str) {
    let width = usize::from(area.width);
    let percent = format!("{pct}%");
    let label = if UnicodeWidthStr::width(label) + 4 <= width {
        label
    } else {
        &percent
    };
    let remaining = width.saturating_sub(UnicodeWidthStr::width(label) + 1);
    let text = if remaining >= 2 {
        let filled = remaining * usize::from(pct) / 100;
        format!(
            "{}{} {label}",
            "█".repeat(filled),
            "░".repeat(remaining - filled)
        )
    } else {
        truncate_to_width(label, width)
    };
    frame.render_widget(Paragraph::new(text), area);
}

/// Preserve fractional progress for native gauges while keeping the integer label.
fn resolve_gauge_ratio(node: &ComponentSpec, rt: &UiRuntimeState) -> f64 {
    if node.state.bind.is_none() {
        if let Some(ratio) = node.props.get("ratio").and_then(Value::as_f64) {
            return ratio.clamp(0.0, 1.0);
        }
    }
    f64::from(resolve_gauge_percent(node, rt)) / 100.0
}

fn resolve_gauge_percent(node: &ComponentSpec, rt: &UiRuntimeState) -> u16 {
    if node.state.bind.is_none() {
        if let Some(ratio) = node.props.get("ratio").and_then(Value::as_f64) {
            return (ratio.clamp(0.0, 1.0) * 100.0).round() as u16;
        }
    }
    if let Some(bind) = &node.state.bind {
        if let Some(v) = resolve_state_ref(bind, rt).and_then(Value::as_u64) {
            return (v.min(100)) as u16;
        }
    }
    let val = node
        .props
        .get("value")
        .or_else(|| node.props.get("percent"));
    match val {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0).clamp(0.0, 100.0).round() as u16,
        Some(Value::String(s)) => resolve_state_ref(s, rt)
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
            .clamp(0.0, 100.0)
            .round() as u16,
        _ => 0,
    }
}

fn render_sparkline(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
    rt: &UiRuntimeState,
    support: ColorSupport,
) {
    let data: Vec<Option<u64>> = if let Some(Value::String(s)) = node.props.get("data") {
        resolve_state_ref(s, rt)
            .and_then(Value::as_array)
            .map(|values| values.iter().map(Value::as_u64).collect())
            .unwrap_or_default()
    } else {
        node.props
            .get("data")
            .and_then(Value::as_array)
            .map(|values| values.iter().map(Value::as_u64).collect())
            .unwrap_or_default()
    };

    // Ratatui distinguishes an absent sample (None) from the number zero.
    let mut widget = Sparkline::default().data(data).style(resolved.style);
    if node.props.get("direction").and_then(Value::as_str) == Some("right-to-left") {
        widget = widget.direction(ratatui::widgets::RenderDirection::RightToLeft);
    }
    if let Some(set) = node.props.get("bar_set").and_then(Value::as_str) {
        widget = match set {
            "three-levels" => widget.bar_set(bar::THREE_LEVELS),
            "nine-levels" => widget.bar_set(bar::NINE_LEVELS),
            _ => widget,
        };
    }
    if let Some(symbol) = node.props.get("absent_symbol").and_then(Value::as_str) {
        widget = widget.absent_value_symbol(symbol.to_owned());
    }
    if let Some(color) = widget_color(node, "absent_color", resolved, support) {
        widget = widget.absent_value_style(Style::default().fg(color));
    }
    if let Some(max) = node.props.get("max").and_then(Value::as_u64) {
        widget = widget.max(max);
    }
    frame.render_widget(widget, area);
}

fn render_bar_chart(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
    support: ColorSupport,
) {
    fn color_style(
        value: Option<&str>,
        resolved: &ResolvedStyle,
        support: ColorSupport,
    ) -> Option<Style> {
        value
            .and_then(|raw| resolve_color(raw, resolved.theme, support).ok())
            .map(|color| Style::default().fg(color))
    }

    fn build_bar(
        entry: &Value,
        resolved: &ResolvedStyle,
        support: ColorSupport,
    ) -> Option<Bar<'static>> {
        let obj = entry.as_object()?;
        let value = obj.get("value")?.as_u64()?;
        let label = obj
            .get("label")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();

        // Owned Strings create owned Lines, so the Bar does not borrow the JSON tree.
        let mut label_line = Line::from(label);
        if let Some(style) = color_style(
            obj.get("label_color").and_then(Value::as_str),
            resolved,
            support,
        ) {
            label_line = label_line.style(style);
        }

        let mut bar = Bar::default().value(value).label(label_line);
        if let Some(text) = obj
            .get("text_value")
            .or_else(|| obj.get("text"))
            .and_then(Value::as_str)
        {
            bar = bar.text_value(text.to_owned());
        }
        if let Some(style) =
            color_style(obj.get("color").and_then(Value::as_str), resolved, support)
        {
            bar = bar.style(style);
        }
        if let Some(style) = color_style(
            obj.get("value_color").and_then(Value::as_str),
            resolved,
            support,
        ) {
            bar = bar.value_style(style);
        }
        Some(bar)
    }

    fn build_group(
        group: &Value,
        resolved: &ResolvedStyle,
        support: ColorSupport,
    ) -> Option<BarGroup<'static>> {
        let obj = group.as_object()?;
        let bars = obj
            .get("bars")?
            .as_array()?
            .iter()
            .filter_map(|entry| build_bar(entry, resolved, support))
            .collect::<Vec<_>>();
        if bars.is_empty() {
            return None;
        }
        let label = obj.get("label").and_then(Value::as_str);
        match label {
            Some(label) => {
                let mut line = Line::from(label.to_owned());
                if let Some(style) = color_style(
                    obj.get("label_color").and_then(Value::as_str),
                    resolved,
                    support,
                ) {
                    line = line.style(style);
                }
                Some(BarGroup::with_label(line, bars))
            }
            None => Some(BarGroup::new(bars)),
        }
    }

    let mut groups = Vec::<BarGroup<'static>>::new();
    // Keep the original flat bars contract as an unlabeled first group.
    if let Some(entries) = node.props.get("bars").and_then(Value::as_array) {
        let bars = entries
            .iter()
            .filter_map(|entry| build_bar(entry, resolved, support))
            .collect::<Vec<_>>();
        if !bars.is_empty() {
            groups.push(BarGroup::new(bars));
        }
    }
    if let Some(values) = node.props.get("groups").and_then(Value::as_array) {
        groups.extend(
            values
                .iter()
                .filter_map(|group| build_group(group, resolved, support)),
        );
    }

    let bar_width = node
        .props
        .get("bar_width")
        .and_then(Value::as_u64)
        .unwrap_or(3) as u16;
    let bar_gap = node
        .props
        .get("bar_gap")
        .and_then(Value::as_u64)
        .unwrap_or(1) as u16;

    let default_bar_style = widget_color(node, "bar_color", resolved, support).map_or_else(
        || Style::default().fg(resolved.theme.primary),
        |color| Style::default().fg(color),
    );
    let default_value_style = widget_color(node, "value_color", resolved, support).map_or_else(
        || {
            Style::default()
                .fg(resolved.theme.foreground)
                .add_modifier(Modifier::BOLD)
        },
        |color| Style::default().fg(color).add_modifier(Modifier::BOLD),
    );
    let default_label_style = widget_color(node, "label_color", resolved, support).map_or_else(
        || Style::default().fg(resolved.theme.muted),
        |color| Style::default().fg(color),
    );

    let mut chart = BarChart::default()
        .bar_width(bar_width)
        .bar_gap(bar_gap)
        .bar_style(default_bar_style)
        .value_style(default_value_style)
        .label_style(default_label_style);

    if let Some(group_gap) = node.props.get("group_gap").and_then(Value::as_u64) {
        chart = chart.group_gap(group_gap as u16);
    }
    if let Some(set) = node.props.get("bar_set").and_then(Value::as_str) {
        chart = match set {
            "three-levels" => chart.bar_set(bar::THREE_LEVELS),
            "nine-levels" => chart.bar_set(bar::NINE_LEVELS),
            _ => chart,
        };
    }
    for group in groups {
        chart = chart.data(group);
    }
    if let Some(max) = node.props.get("max").and_then(Value::as_u64) {
        chart = chart.max(max);
    }
    if prop_str(node, "direction").as_deref() == Some("horizontal") {
        chart = chart.direction(Direction::Horizontal);
    }
    frame.render_widget(chart, area);
}
fn native_marker(raw: Option<&str>) -> Marker {
    match raw.unwrap_or("braille") {
        "dot" => Marker::Dot,
        "block" => Marker::Block,
        "bar" => Marker::Bar,
        "half-block" => Marker::HalfBlock,
        "quadrant" => Marker::Quadrant,
        "sextant" => Marker::Sextant,
        "octant" => Marker::Octant,
        value if value.starts_with("custom:") => value
            .strip_prefix("custom:")
            .and_then(|value| value.chars().next())
            .map(Marker::Custom)
            .unwrap_or(Marker::Braille),
        _ => Marker::Braille,
    }
}

fn chart_alignment(raw: Option<&str>) -> Alignment {
    match raw {
        Some("center") => Alignment::Center,
        Some("right") => Alignment::Right,
        _ => Alignment::Left,
    }
}

fn chart_legend_position(raw: Option<&str>) -> Option<LegendPosition> {
    match raw.unwrap_or("top-right") {
        "hidden" => None,
        "top" => Some(LegendPosition::Top),
        "top-left" => Some(LegendPosition::TopLeft),
        "left" => Some(LegendPosition::Left),
        "right" => Some(LegendPosition::Right),
        "bottom" => Some(LegendPosition::Bottom),
        "bottom-left" => Some(LegendPosition::BottomLeft),
        "bottom-right" => Some(LegendPosition::BottomRight),
        _ => Some(LegendPosition::TopRight),
    }
}

fn chart_axis_labels(node: &ComponentSpec, key: &str, min: f64, max: f64) -> Vec<String> {
    node.props
        .get(key)
        .and_then(Value::as_array)
        .map(|values| values.iter().map(value_to_string).collect())
        .filter(|labels: &Vec<String>| labels.len() >= 2)
        .unwrap_or_else(|| vec![format!("{min:.0}"), format!("{max:.0}")])
}

fn chart_bounds(
    node: &ComponentSpec,
    key: &str,
    datasets: &[OwnedChartDataset],
    x_axis: bool,
) -> [f64; 2] {
    if let Some(bounds) = node.props.get(key).and_then(Value::as_array) {
        if let (Some(min), Some(max)) = (
            bounds.first().and_then(Value::as_f64),
            bounds.get(1).and_then(Value::as_f64),
        ) {
            if min < max {
                return [min, max];
            }
        }
    }

    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for dataset in datasets {
        for &(x, y) in &dataset.points {
            let value = if x_axis { x } else { y };
            min = min.min(value);
            max = max.max(value);
        }
        if !x_axis && matches!(dataset.graph_type, GraphType::Area) {
            min = min.min(dataset.fill_to_y);
            max = max.max(dataset.fill_to_y);
        }
    }
    if !min.is_finite() || !max.is_finite() {
        return [0.0, 10.0];
    }
    if min == max {
        return [min - 1.0, max + 1.0];
    }
    [min, max]
}

struct OwnedChartDataset {
    name: String,
    points: Vec<(f64, f64)>,
    graph_type: GraphType,
    marker: Marker,
    color: Color,
    fill_to_y: f64,
}

fn render_chart(frame: &mut Frame<'_>, area: Rect, node: &ComponentSpec, resolved: &ResolvedStyle) {
    let datasets_owned: Vec<OwnedChartDataset> = node
        .props
        .get("datasets")
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .enumerate()
                .map(|(index, dataset)| {
                    let name = dataset
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("series")
                        .to_owned();
                    let points = dataset
                        .get("points")
                        .or_else(|| dataset.get("data"))
                        .and_then(Value::as_array)
                        .map(|points| {
                            points
                                .iter()
                                .filter_map(|point| {
                                    let pair = point.as_array()?;
                                    Some((pair.first()?.as_f64()?, pair.get(1)?.as_f64()?))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let graph_type = match dataset.get("kind").and_then(Value::as_str) {
                        Some("scatter") => GraphType::Scatter,
                        Some("bar") => GraphType::Bar,
                        Some("area") => GraphType::Area,
                        _ => GraphType::Line,
                    };
                    let marker = native_marker(dataset.get("marker").and_then(Value::as_str));
                    let color = dataset
                        .get("color")
                        .and_then(Value::as_str)
                        .and_then(|raw| {
                            resolve_color(raw, resolved.theme, ColorSupport::TrueColor).ok()
                        })
                        .unwrap_or(if index % 2 == 0 {
                            resolved.theme.primary
                        } else {
                            resolved.theme.accent
                        });
                    let fill_to_y = dataset
                        .get("fill_to_y")
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0);
                    OwnedChartDataset {
                        name,
                        points,
                        graph_type,
                        marker,
                        color,
                        fill_to_y,
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let datasets: Vec<Dataset<'_>> = datasets_owned
        .iter()
        .map(|dataset| {
            Dataset::default()
                .name(dataset.name.as_str())
                .marker(dataset.marker)
                .graph_type(dataset.graph_type)
                .style(Style::default().fg(dataset.color))
                .fill_to_y(dataset.fill_to_y)
                .data(&dataset.points)
        })
        .collect();

    let [x_min, x_max] = chart_bounds(node, "x_bounds", &datasets_owned, true);
    let [y_min, y_max] = chart_bounds(node, "y_bounds", &datasets_owned, false);
    let x_labels = chart_axis_labels(node, "x_labels", x_min, x_max);
    let y_labels = chart_axis_labels(node, "y_labels", y_min, y_max);

    let x_axis_color = widget_color(node, "x_axis_color", resolved, ColorSupport::TrueColor)
        .unwrap_or(resolved.theme.muted);
    let y_axis_color = widget_color(node, "y_axis_color", resolved, ColorSupport::TrueColor)
        .unwrap_or(resolved.theme.muted);
    let x_title_color = widget_color(node, "x_title_color", resolved, ColorSupport::TrueColor)
        .unwrap_or(x_axis_color);
    let y_title_color = widget_color(node, "y_title_color", resolved, ColorSupport::TrueColor)
        .unwrap_or(y_axis_color);

    let x_title = Line::from(prop_str(node, "x_title").unwrap_or_default())
        .style(Style::default().fg(x_title_color));
    let y_title = Line::from(prop_str(node, "y_title").unwrap_or_default())
        .style(Style::default().fg(y_title_color));
    let x_axis = Axis::default()
        .title(x_title)
        .style(Style::default().fg(x_axis_color))
        .bounds([x_min, x_max])
        .labels(x_labels)
        .labels_alignment(chart_alignment(
            node.props.get("x_labels_align").and_then(Value::as_str),
        ));
    let y_axis = Axis::default()
        .title(y_title)
        .style(Style::default().fg(y_axis_color))
        .bounds([y_min, y_max])
        .labels(y_labels)
        .labels_alignment(chart_alignment(
            node.props.get("y_labels_align").and_then(Value::as_str),
        ));

    let mut chart = Chart::new(datasets)
        .style(resolved.style)
        .x_axis(x_axis)
        .y_axis(y_axis)
        .legend_position(chart_legend_position(
            node.props.get("legend_position").and_then(Value::as_str),
        ));

    if let (Some(width), Some(height)) = (
        node.props
            .get("legend_width_constraint")
            .and_then(Value::as_str),
        node.props
            .get("legend_height_constraint")
            .and_then(Value::as_str),
    ) {
        if let (Ok(width), Ok(height)) = (
            SizeConstraint::parse_str(width),
            SizeConstraint::parse_str(height),
        ) {
            chart = chart.hidden_legend_constraints((
                width.to_ratatui(area.width),
                height.to_ratatui(area.height),
            ));
        }
    }
    frame.render_widget(chart, area);
}
fn calendar_date_from_event(
    event: &Value,
    default_year: i32,
    default_month: time::Month,
) -> Option<time::Date> {
    if let Some(day) = event.get("day").and_then(Value::as_u64) {
        return time::Date::from_calendar_date(
            default_year,
            default_month,
            u8::try_from(day).ok()?,
        )
        .ok();
    }
    let raw = event.get("date").and_then(Value::as_str)?;
    let mut parts = raw.split('-');
    let year = parts.next()?.parse::<i32>().ok()?;
    let month = parts.next()?.parse::<u8>().ok()?;
    let day = parts.next()?.parse::<u8>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let month = time::Month::try_from(month).ok()?;
    time::Date::from_calendar_date(year, month, day).ok()
}

fn calendar_event_style(event: &Value, resolved: &ResolvedStyle) -> Style {
    let mut style = Style::default();
    if let Some(color) = event
        .get("fg")
        .or_else(|| event.get("color"))
        .and_then(Value::as_str)
        .and_then(|raw| resolve_color(raw, resolved.theme, ColorSupport::TrueColor).ok())
    {
        style = style.fg(color);
    }
    if let Some(color) = event
        .get("bg")
        .and_then(Value::as_str)
        .and_then(|raw| resolve_color(raw, resolved.theme, ColorSupport::TrueColor).ok())
    {
        style = style.bg(color);
    }
    if event.get("bold").and_then(Value::as_bool).unwrap_or(false) {
        style = style.add_modifier(Modifier::BOLD);
    }
    if event
        .get("italic")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        style = style.add_modifier(Modifier::ITALIC);
    }
    if event
        .get("underline")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        style = style.add_modifier(Modifier::UNDERLINED);
    }
    if event.get("dim").and_then(Value::as_bool).unwrap_or(false) {
        style = style.add_modifier(Modifier::DIM);
    }
    if event
        .get("reverse")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        style = style.add_modifier(Modifier::REVERSED);
    }
    style
}

fn render_calendar(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
) {
    let year = node
        .props
        .get("year")
        .and_then(Value::as_i64)
        .unwrap_or(2026) as i32;
    let month_num = node
        .props
        .get("month")
        .and_then(Value::as_u64)
        .unwrap_or(11) as u8;
    let day_num = node.props.get("day").and_then(Value::as_u64).unwrap_or(1) as u8;
    let Ok(month) = time::Month::try_from(month_num) else {
        return;
    };
    let Ok(date) = time::Date::from_calendar_date(year, month, day_num) else {
        return;
    };

    let today_style = Style::default()
        .fg(
            widget_color(node, "today_color", resolved, ColorSupport::TrueColor)
                .unwrap_or(resolved.theme.accent),
        )
        .bg(
            widget_color(node, "today_bg", resolved, ColorSupport::TrueColor)
                .unwrap_or(Color::Reset),
        )
        .add_modifier(Modifier::BOLD);
    let mut store = if node
        .props
        .get("show_today")
        .and_then(Value::as_bool)
        .unwrap_or(true)
    {
        CalendarEventStore::today(today_style)
    } else {
        CalendarEventStore::default()
    };

    let highlight_style = Style::default()
        .fg(
            widget_color(node, "highlight_color", resolved, ColorSupport::TrueColor)
                .unwrap_or(resolved.theme.selected_fg),
        )
        .bg(
            widget_color(node, "highlight_bg", resolved, ColorSupport::TrueColor)
                .unwrap_or(resolved.theme.primary),
        )
        .add_modifier(Modifier::BOLD);
    if let Some(highlights) = node.props.get("highlights").and_then(Value::as_array) {
        for item in highlights {
            if let Some(day) = item.as_u64().and_then(|value| u8::try_from(value).ok()) {
                if let Ok(highlight_date) = time::Date::from_calendar_date(year, month, day) {
                    store.add(highlight_date, highlight_style);
                }
            }
        }
    }

    if let Some(events) = node.props.get("events").and_then(Value::as_array) {
        for event in events {
            if let Some(event_date) = calendar_date_from_event(event, year, month) {
                store.add(event_date, calendar_event_style(event, resolved));
            }
        }
    }

    let mut calendar = Monthly::new(date, store).default_style(resolved.style);
    if node
        .props
        .get("show_month")
        .and_then(Value::as_bool)
        .unwrap_or(true)
    {
        let style = Style::default()
            .fg(
                widget_color(node, "month_color", resolved, ColorSupport::TrueColor)
                    .unwrap_or(resolved.theme.primary),
            )
            .add_modifier(Modifier::BOLD);
        calendar = calendar.show_month_header(style);
    }
    if node
        .props
        .get("show_weekdays")
        .and_then(Value::as_bool)
        .unwrap_or(true)
    {
        let style = Style::default().fg(widget_color(
            node,
            "weekdays_color",
            resolved,
            ColorSupport::TrueColor,
        )
        .unwrap_or(resolved.theme.muted));
        calendar = calendar.show_weekdays_header(style);
    }
    if node
        .props
        .get("show_surrounding")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        let style = Style::default().fg(widget_color(
            node,
            "surrounding_color",
            resolved,
            ColorSupport::TrueColor,
        )
        .unwrap_or(resolved.theme.muted));
        calendar = calendar.show_surrounding(style);
    }
    frame.render_widget(calendar, area);
}
fn render_canvas(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
) {
    let x_bounds = parse_bounds_pair(node.props.get("x_bounds"), [0.0, 100.0]);
    let y_bounds = parse_bounds_pair(node.props.get("y_bounds"), [0.0, 100.0]);
    let marker = native_marker(node.props.get("marker").and_then(Value::as_str));
    let shapes = node
        .props
        .get("shapes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let theme = resolved.theme;
    let default_map_resolution = match node.props.get("map_resolution").and_then(Value::as_str) {
        Some("low") => MapResolution::Low,
        _ => MapResolution::High,
    };
    let background = node
        .props
        .get("background_color")
        .and_then(Value::as_str)
        .and_then(|raw| resolve_color(raw, theme, ColorSupport::TrueColor).ok());

    // Sort by an optional numeric layer while preserving input order within each layer.
    // Context::layer() is native Ratatui behavior, not a RodTUI compositor.
    let mut indexed_shapes: Vec<(usize, i64, Value)> = shapes
        .into_iter()
        .enumerate()
        .map(|(index, shape)| {
            let layer = shape.get("layer").and_then(Value::as_i64).unwrap_or(0);
            (index, layer, shape)
        })
        .collect();
    indexed_shapes.sort_by_key(|(index, layer, _)| (*layer, *index));

    let paint = move |ctx: &mut ratatui::widgets::canvas::Context<'_>| {
        let mut active_layer: Option<i64> = None;
        let mut active_marker = marker;
        for (_, layer, shape) in &indexed_shapes {
            if active_layer.is_some_and(|current| current != *layer) {
                ctx.layer();
            }
            active_layer = Some(*layer);

            let requested_marker = shape
                .get("marker")
                .and_then(Value::as_str)
                .map(|raw| native_marker(Some(raw)))
                .unwrap_or(marker);
            if requested_marker != active_marker {
                ctx.marker(requested_marker);
                active_marker = requested_marker;
            }

            let kind = shape.get("type").and_then(Value::as_str).unwrap_or("");
            let color = shape
                .get("color")
                .and_then(Value::as_str)
                .and_then(|raw| resolve_color(raw, theme, ColorSupport::TrueColor).ok())
                .unwrap_or(theme.primary);
            match kind {
                "line" => {
                    ctx.draw(&CanvasLine {
                        x1: shape.get("x1").and_then(Value::as_f64).unwrap_or(0.0),
                        y1: shape.get("y1").and_then(Value::as_f64).unwrap_or(0.0),
                        x2: shape.get("x2").and_then(Value::as_f64).unwrap_or(0.0),
                        y2: shape.get("y2").and_then(Value::as_f64).unwrap_or(0.0),
                        color,
                    });
                }
                "filled-line" | "filled_line" | "area-line" => {
                    ctx.draw(&FilledLine {
                        x1: shape.get("x1").and_then(Value::as_f64).unwrap_or(0.0),
                        y1: shape.get("y1").and_then(Value::as_f64).unwrap_or(0.0),
                        x2: shape.get("x2").and_then(Value::as_f64).unwrap_or(0.0),
                        y2: shape.get("y2").and_then(Value::as_f64).unwrap_or(0.0),
                        fill_to_y: shape
                            .get("fill_to_y")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0),
                        color,
                    });
                }
                "rectangle" | "rect" => {
                    ctx.draw(&Rectangle {
                        x: shape.get("x").and_then(Value::as_f64).unwrap_or(0.0),
                        y: shape.get("y").and_then(Value::as_f64).unwrap_or(0.0),
                        width: shape.get("width").and_then(Value::as_f64).unwrap_or(10.0),
                        height: shape.get("height").and_then(Value::as_f64).unwrap_or(10.0),
                        color,
                    });
                }
                "circle" => {
                    ctx.draw(&Circle {
                        x: shape.get("x").and_then(Value::as_f64).unwrap_or(50.0),
                        y: shape.get("y").and_then(Value::as_f64).unwrap_or(50.0),
                        radius: shape.get("radius").and_then(Value::as_f64).unwrap_or(10.0),
                        color,
                    });
                }
                "points" => {
                    let coords: Vec<(f64, f64)> = shape
                        .get("coords")
                        .and_then(Value::as_array)
                        .map(|values| {
                            values
                                .iter()
                                .filter_map(|point| {
                                    let pair = point.as_array()?;
                                    Some((pair.first()?.as_f64()?, pair.get(1)?.as_f64()?))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    ctx.draw(&Points {
                        coords: &coords,
                        color,
                    });
                }
                "label" | "text" => {
                    let x = shape.get("x").and_then(Value::as_f64).unwrap_or(0.0);
                    let y = shape.get("y").and_then(Value::as_f64).unwrap_or(0.0);
                    let text = shape
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    let mut style = Style::default().fg(color);
                    if shape.get("bold").and_then(Value::as_bool).unwrap_or(false) {
                        style = style.add_modifier(Modifier::BOLD);
                    }
                    if shape
                        .get("italic")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                    {
                        style = style.add_modifier(Modifier::ITALIC);
                    }
                    if shape
                        .get("underline")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                    {
                        style = style.add_modifier(Modifier::UNDERLINED);
                    }
                    ctx.print(x, y, Span::styled(text, style));
                }
                "map" => {
                    let resolution = match shape.get("resolution").and_then(Value::as_str) {
                        Some("low") => MapResolution::Low,
                        Some("high") => MapResolution::High,
                        _ => default_map_resolution,
                    };
                    ctx.draw(&Map { resolution, color });
                }
                _ => {}
            }
        }
    };

    let mut canvas = Canvas::default()
        .marker(marker)
        .x_bounds(x_bounds)
        .y_bounds(y_bounds)
        .paint(paint);
    if let Some(background) = background {
        canvas = canvas.background_color(background);
    }
    frame.render_widget(canvas, area);
}
fn parse_bounds_pair(val: Option<&Value>, default: [f64; 2]) -> [f64; 2] {
    if let Some(arr) = val.and_then(Value::as_array) {
        if arr.len() >= 2 {
            if let (Some(a), Some(b)) = (arr[0].as_f64(), arr[1].as_f64()) {
                return [a, b];
            }
        }
    }
    default
}

fn optional_scrollbar_symbol(value: Option<&str>) -> Option<&str> {
    match value {
        Some("none" | "off" | "hidden") | None => None,
        Some(symbol) => Some(symbol),
    }
}

fn render_scrollbar(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
) {
    let total = node
        .props
        .get("total")
        .and_then(Value::as_u64)
        .unwrap_or(10) as usize;
    if total == 0 || area.width == 0 || area.height == 0 {
        return;
    }
    let position = node
        .props
        .get("position")
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    let orientation = match prop_str(node, "orientation").as_deref() {
        Some("horizontal" | "bottom") => ScrollbarOrientation::HorizontalBottom,
        Some("horizontal-top" | "top") => ScrollbarOrientation::HorizontalTop,
        Some("vertical-left" | "left") => ScrollbarOrientation::VerticalLeft,
        _ => ScrollbarOrientation::VerticalRight,
    };

    let is_vertical = matches!(
        orientation,
        ScrollbarOrientation::VerticalLeft | ScrollbarOrientation::VerticalRight
    );
    let symbol_set = prop_str(node, "symbol_set").unwrap_or_else(|| "auto".into());
    let symbols = match (symbol_set.as_str(), is_vertical) {
        ("single", true) => Some(scrollbar_symbols::VERTICAL),
        ("single", false) => Some(scrollbar_symbols::HORIZONTAL),
        ("double", true) => Some(scrollbar_symbols::DOUBLE_VERTICAL),
        ("double", false) => Some(scrollbar_symbols::DOUBLE_HORIZONTAL),
        _ => None,
    };

    let mut scrollbar = Scrollbar::new(orientation).style(resolved.style);
    if let Some(symbols) = symbols {
        scrollbar = scrollbar.symbols(symbols);
    }
    if let Some(symbol) = node.props.get("thumb_symbol").and_then(Value::as_str) {
        scrollbar = scrollbar.thumb_symbol(symbol);
    }
    if node.props.contains_key("track_symbol") {
        scrollbar = scrollbar.track_symbol(optional_scrollbar_symbol(
            node.props.get("track_symbol").and_then(Value::as_str),
        ));
    }
    if node.props.contains_key("begin_symbol") {
        scrollbar = scrollbar.begin_symbol(optional_scrollbar_symbol(
            node.props.get("begin_symbol").and_then(Value::as_str),
        ));
    }
    if node.props.contains_key("end_symbol") {
        scrollbar = scrollbar.end_symbol(optional_scrollbar_symbol(
            node.props.get("end_symbol").and_then(Value::as_str),
        ));
    }
    if let Some(color) = widget_color(node, "thumb_color", resolved, ColorSupport::TrueColor) {
        scrollbar = scrollbar.thumb_style(Style::default().fg(color));
    }
    if let Some(color) = widget_color(node, "track_color", resolved, ColorSupport::TrueColor) {
        scrollbar = scrollbar.track_style(Style::default().fg(color));
    }
    if let Some(color) = widget_color(node, "begin_color", resolved, ColorSupport::TrueColor) {
        scrollbar = scrollbar.begin_style(Style::default().fg(color));
    }
    if let Some(color) = widget_color(node, "end_color", resolved, ColorSupport::TrueColor) {
        scrollbar = scrollbar.end_style(Style::default().fg(color));
    }

    let mut state = ScrollbarState::new(total).position(position.min(total.saturating_sub(1)));
    if let Some(viewport) = node.props.get("viewport_length").and_then(Value::as_u64) {
        state = state.viewport_content_length(viewport as usize);
    }
    frame.render_stateful_widget(scrollbar, area, &mut state);
}
fn render_list(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
    rt: &mut UiRuntimeState,
    cursor: &mut usize,
) {
    let items_vec = focusable_items(node);
    let idx = *cursor;
    *cursor += 1;
    rt.visible_focus_ids.push(idx);
    let selected = rt.selections.get(idx).copied();
    let is_focused = rt.focus == idx;
    let is_multi = node.kind == "multi_select"
        || node
            .props
            .get("multi")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    let raw_items = node
        .props
        .get("items")
        .or_else(|| node.props.get("options"))
        .and_then(Value::as_array);
    let list_items: Vec<ListItem> = items_vec
        .iter()
        .enumerate()
        .map(|(i, plain)| {
            let raw = raw_items.and_then(|items| items.get(i));
            let mut text = raw
                .map(|value| rich_text_from_value(value, resolved, ColorSupport::TrueColor))
                .unwrap_or_else(|| Text::from(plain.clone()));

            if is_multi {
                let marked = rt
                    .multi_selected
                    .get(idx)
                    .is_some_and(|set| set.contains(&i));
                let marker = Span::styled(
                    if marked { "● " } else { "○ " },
                    Style::default().fg(if marked {
                        resolved.theme.primary
                    } else {
                        resolved.theme.muted
                    }),
                );
                if let Some(first) = text.lines.first_mut() {
                    first.spans.insert(0, marker);
                } else {
                    text.lines.push(Line::from(marker));
                }
            }

            let mut item = ListItem::new(text);
            if let Some(raw) = raw {
                item = item.style(rich_style_from_value(
                    raw,
                    resolved,
                    ColorSupport::TrueColor,
                ));
            }
            item
        })
        .collect();

    if list_items.is_empty() {
        if let Some(empty_slot) = node.slots.get("empty") {
            let mut slot_cursor = 0;
            render_component(
                frame,
                area,
                empty_slot,
                resolved.style,
                ThemeName::Default,
                ColorSupport::TrueColor,
                rt,
                &mut slot_cursor,
            );
        } else {
            let empty_msg = prop_str(node, "empty_text").unwrap_or_else(|| "(empty)".into());
            frame.render_widget(
                Paragraph::new(empty_msg).style(Style::default().fg(resolved.theme.muted)),
                area,
            );
        }
        return;
    }

    let highlight_style = if is_focused {
        Style::default()
            .fg(resolved.theme.selected_fg)
            .bg(resolved.theme.selected_bg)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().add_modifier(Modifier::UNDERLINED)
    };

    let mut state = ListState::default()
        .with_selected(selected)
        .with_offset(rt.scroll_offsets.get(idx).copied().unwrap_or(0));
    let mut list = List::new(list_items)
        .style(resolved.style)
        .highlight_style(
            Style::default()
                .fg(
                    widget_color(node, "highlight_fg", resolved, ColorSupport::TrueColor)
                        .unwrap_or_else(|| {
                            highlight_style.fg.unwrap_or(resolved.theme.selected_fg)
                        }),
                )
                .bg(
                    widget_color(node, "highlight_bg", resolved, ColorSupport::TrueColor)
                        .unwrap_or_else(|| {
                            highlight_style.bg.unwrap_or(resolved.theme.selected_bg)
                        }),
                )
                .add_modifier(if is_focused {
                    Modifier::BOLD
                } else {
                    Modifier::UNDERLINED
                }),
        )
        .highlight_symbol(prop_str(node, "highlight_symbol").unwrap_or_else(|| "❯ ".into()))
        .highlight_spacing(parse_highlight_spacing(
            node.props.get("highlight_spacing").and_then(Value::as_str),
        ))
        .repeat_highlight_symbol(
            node.props
                .get("repeat_highlight_symbol")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        )
        .scroll_padding(
            node.props
                .get("scroll_padding")
                .and_then(Value::as_u64)
                .unwrap_or(0) as usize,
        );
    if node.props.get("direction").and_then(Value::as_str) == Some("bottom-to-top") {
        list = list.direction(ListDirection::BottomToTop);
    }
    frame.render_stateful_widget(list, area, &mut state);
    if let Some(slot) = rt.scroll_offsets.get_mut(idx) {
        *slot = state.offset();
    }
}

fn parse_highlight_spacing(raw: Option<&str>) -> HighlightSpacing {
    match raw.unwrap_or("always") {
        "never" => HighlightSpacing::Never,
        "when-selected" => HighlightSpacing::WhenSelected,
        _ => HighlightSpacing::Always,
    }
}

fn parse_native_flex(raw: Option<&str>) -> Flex {
    match raw.unwrap_or("start") {
        "legacy" => Flex::Legacy,
        "center" => Flex::Center,
        "end" => Flex::End,
        "space-between" => Flex::SpaceBetween,
        "space-around" => Flex::SpaceAround,
        "space-evenly" => Flex::SpaceEvenly,
        _ => Flex::Start,
    }
}

fn render_table(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
    rt: &mut UiRuntimeState,
    cursor: &mut usize,
) {
    let header_value = node
        .props
        .get("header")
        .or_else(|| node.props.get("headers"));
    let header_cells = header_value.map(table_row_plain_cells).unwrap_or_default();
    let rows_data = node
        .props
        .get("rows")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let col_count = header_cells.len().max(
        rows_data
            .iter()
            .map(|row| table_row_plain_cells(row).len())
            .max()
            .unwrap_or(1),
    );
    let widths: Vec<Constraint> = node
        .props
        .get("widths")
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .map(|value| {
                    let raw = value_to_string(value);
                    SizeConstraint::parse_str(&raw)
                        .map(|size| size.to_ratatui(area.width))
                        .unwrap_or(Constraint::Fill(1))
                })
                .collect()
        })
        .filter(|widths: &Vec<Constraint>| !widths.is_empty())
        .unwrap_or_else(|| vec![Constraint::Fill(1); col_count.max(1)]);

    let header = header_value.map(|value| {
        let row = rich_table_row(value, resolved, ColorSupport::TrueColor);
        if node.props.contains_key("header") {
            row
        } else {
            row.style(
                Style::default()
                    .fg(resolved.theme.primary)
                    .add_modifier(Modifier::BOLD),
            )
        }
    });
    let footer = node.props.get("footer").map(|value| {
        let row = rich_table_row(value, resolved, ColorSupport::TrueColor);
        if value.is_array() {
            row.style(Style::default().fg(resolved.theme.muted))
        } else {
            row
        }
    });

    let idx = *cursor;
    *cursor += 1;
    rt.visible_focus_ids.push(idx);
    let selected = rt.selections.get(idx).copied();
    let is_focused = rt.focus == idx;
    let row_highlight = if is_focused {
        Style::default()
            .fg(
                widget_color(node, "row_highlight_fg", resolved, ColorSupport::TrueColor)
                    .unwrap_or(resolved.theme.selected_fg),
            )
            .bg(
                widget_color(node, "row_highlight_bg", resolved, ColorSupport::TrueColor)
                    .unwrap_or(resolved.theme.selected_bg),
            )
    } else {
        Style::default().add_modifier(Modifier::UNDERLINED)
    };
    let column_highlight = Style::default().fg(widget_color(
        node,
        "column_highlight_fg",
        resolved,
        ColorSupport::TrueColor,
    )
    .unwrap_or(resolved.theme.accent));
    let cell_highlight = Style::default()
        .fg(
            widget_color(node, "cell_highlight_fg", resolved, ColorSupport::TrueColor)
                .unwrap_or(resolved.theme.selected_fg),
        )
        .bg(
            widget_color(node, "cell_highlight_bg", resolved, ColorSupport::TrueColor)
                .unwrap_or(resolved.theme.selected_bg),
        )
        .add_modifier(Modifier::BOLD);

    let rows = rows_data
        .iter()
        .map(|row| rich_table_row(row, resolved, ColorSupport::TrueColor));
    let selected_column = node
        .props
        .get("selected_column")
        .and_then(Value::as_u64)
        .map(|value| value as usize);
    let mut state = TableState::default()
        .with_selected(selected)
        .with_selected_column(selected_column)
        .with_offset(rt.scroll_offsets.get(idx).copied().unwrap_or(0));

    let mut table = Table::new(rows, widths).style(resolved.style);
    if let Some(header) = header {
        table = table.header(header);
    }
    table = table
        .column_spacing(
            node.props
                .get("column_spacing")
                .and_then(Value::as_u64)
                .unwrap_or(1) as u16,
        )
        .flex(parse_native_flex(
            node.props.get("flex").and_then(Value::as_str),
        ))
        .row_highlight_style(row_highlight)
        .column_highlight_style(column_highlight)
        .cell_highlight_style(cell_highlight)
        .highlight_symbol(prop_str(node, "highlight_symbol").unwrap_or_else(|| "❯ ".into()))
        .highlight_spacing(parse_highlight_spacing(
            node.props.get("highlight_spacing").and_then(Value::as_str),
        ));
    if let Some(footer) = footer {
        table = table.footer(footer);
    }
    frame.render_stateful_widget(table, area, &mut state);
    if let Some(slot) = rt.scroll_offsets.get_mut(idx) {
        *slot = state.offset();
    }
}
fn render_tabs(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
    support: ColorSupport,
    rt: &mut UiRuntimeState,
    cursor: &mut usize,
) {
    let titles: Vec<Line<'static>> = node
        .props
        .get("titles")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|value| rich_line_from_value(value, resolved, support))
                .collect()
        })
        .unwrap_or_default();

    let idx = *cursor;
    *cursor += 1;
    rt.visible_focus_ids.push(idx);

    let active = rt
        .selection_active
        .get(idx)
        .copied()
        .unwrap_or(true)
        .then(|| rt.selections.get(idx).copied().unwrap_or(0));

    let highlight = node
        .props
        .get("highlight_style")
        .map(|value| rich_style_from_value(value, resolved, support))
        .unwrap_or_else(|| {
            Style::default()
                .fg(widget_color(node, "highlight_fg", resolved, support)
                    .unwrap_or(resolved.theme.selected_fg))
                .bg(widget_color(node, "highlight_bg", resolved, support)
                    .unwrap_or(resolved.theme.selected_bg))
                .add_modifier(Modifier::BOLD)
        });

    let mut widget = Tabs::new(titles)
        .select(active)
        .style(resolved.style)
        .highlight_style(highlight);

    if let Some(value) = node.props.get("divider_rich") {
        widget = widget.divider(rich_span_from_value(value, resolved, support));
    } else if let Some(divider) = prop_str(node, "divider") {
        widget = widget.divider(divider);
    }

    if node.props.contains_key("padding_left_rich")
        || node.props.contains_key("padding_right_rich")
        || node.props.contains_key("padding_left")
        || node.props.contains_key("padding_right")
    {
        let left = node
            .props
            .get("padding_left_rich")
            .map(|value| rich_line_from_value(value, resolved, support))
            .unwrap_or_else(|| {
                Line::from(prop_str(node, "padding_left").unwrap_or_else(|| " ".into()))
            });
        let right = node
            .props
            .get("padding_right_rich")
            .map(|value| rich_line_from_value(value, resolved, support))
            .unwrap_or_else(|| {
                Line::from(prop_str(node, "padding_right").unwrap_or_else(|| " ".into()))
            });
        widget = widget.padding(left, right);
    }

    frame.render_widget(widget, area);
}

fn render_radio(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
    rt: &mut UiRuntimeState,
    cursor: &mut usize,
) {
    let items = focusable_items(node);
    let idx = *cursor;
    *cursor += 1;
    rt.visible_focus_ids.push(idx);
    let selected = rt.selections.get(idx).copied().unwrap_or(0);
    let lines: Vec<Line> = items
        .iter()
        .enumerate()
        .map(|(i, opt)| {
            let mark = if i == selected { "(●)" } else { "( )" };
            let st = if i == selected && rt.focus == idx {
                resolved
                    .style
                    .fg(resolved.theme.primary)
                    .add_modifier(Modifier::BOLD)
            } else {
                resolved.style
            };
            Line::from(Span::styled(format!("{mark} {opt}"), st))
        })
        .collect();
    frame.render_widget(Paragraph::new(lines).style(resolved.style), area);
}

fn render_statusbar(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
) {
    let left = prop_str(node, "left").unwrap_or_default();
    let center = prop_str(node, "center").unwrap_or_default();
    let right = prop_str(node, "right").unwrap_or_default();
    let bar_style = if resolved.style.bg.is_some() {
        resolved.style
    } else {
        Style::default()
            .fg(resolved.theme.foreground)
            .bg(resolved.theme.border)
    };
    let [l_rect, c_rect, r_rect] = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Fill(1),
        Constraint::Fill(1),
    ])
    .areas(area);
    frame.render_widget(Fill::new(" ").style(bar_style), area);
    frame.render_widget(
        Paragraph::new(left)
            .style(bar_style)
            .alignment(Alignment::Left),
        l_rect,
    );
    frame.render_widget(
        Paragraph::new(center)
            .style(bar_style)
            .alignment(Alignment::Center),
        c_rect,
    );
    frame.render_widget(
        Paragraph::new(right)
            .style(bar_style)
            .alignment(Alignment::Right),
        r_rect,
    );
}

fn render_keybindings(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
) {
    let mut spans = Vec::new();
    if let Some(items) = node.props.get("items").and_then(Value::as_array) {
        for (i, entry) in items.iter().enumerate() {
            if i > 0 {
                spans.push(Span::styled(
                    "  •  ",
                    Style::default().fg(resolved.theme.muted),
                ));
            }
            let key = entry.get("key").and_then(Value::as_str).unwrap_or("");
            let desc = entry
                .get("label")
                .or_else(|| entry.get("description"))
                .and_then(Value::as_str)
                .unwrap_or("");
            spans.push(Span::styled(
                key.to_owned(),
                Style::default()
                    .fg(resolved.theme.primary)
                    .add_modifier(Modifier::BOLD),
            ));
            if !desc.is_empty() {
                spans.push(Span::styled(
                    format!(" {desc}"),
                    Style::default().fg(resolved.theme.muted),
                ));
            }
        }
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans))
            .style(resolved.style)
            .alignment(resolved.align),
        area,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_dialog(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
    base_theme: ThemeName,
    support: ColorSupport,
    rt: &mut UiRuntimeState,
    cursor: &mut usize,
) {
    let width = area.width.saturating_sub(4).clamp(1, 60).min(area.width);
    let height = area.height.saturating_sub(2).clamp(3, 20).min(area.height);
    let popup = Rect::new(
        area.x + (area.width.saturating_sub(width)) / 2,
        area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, popup);
    let title = prop_str(node, "title").unwrap_or_else(|| "Dialog".into());
    let block = Block::default()
        .title(format!(" {title} "))
        .borders(Borders::ALL)
        .border_type(ratatui::widgets::BorderType::Rounded)
        .border_style(Style::default().fg(resolved.theme.primary))
        .style(resolved.style);
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    if !node.children.is_empty() {
        render_linear(
            frame,
            inner,
            node,
            Direction::Vertical,
            resolved.style,
            1,
            base_theme,
            support,
            rt,
            cursor,
        );
    } else if let Some(msg) = resolve_prop_text(node, "message", rt) {
        frame.render_widget(
            Paragraph::new(msg)
                .style(resolved.style)
                .wrap(Wrap { trim: false }),
            inner,
        );
    }
}

fn render_text_input_box(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    resolved: &ResolvedStyle,
    rt: &UiRuntimeState,
) {
    let value = resolve_prop_text(node, "value", rt).unwrap_or_default();
    let placeholder = prop_str(node, "placeholder").unwrap_or_default();
    let prompt = prop_str(node, "prompt").unwrap_or_else(|| "› ".into());
    let (display, style) = if value.is_empty() && !placeholder.is_empty() {
        (
            format!("{prompt}{placeholder}"),
            Style::default().fg(resolved.theme.muted),
        )
    } else {
        (format!("{prompt}{value}"), resolved.style)
    };
    frame.render_widget(
        Paragraph::new(display)
            .style(style)
            .wrap(Wrap { trim: false }),
        area,
    );
}

fn prop_str(node: &ComponentSpec, key: &str) -> Option<String> {
    node.props.get(key).map(value_to_string)
}

fn resolve_prop_text(node: &ComponentSpec, key: &str, rt: &UiRuntimeState) -> Option<String> {
    if key == "content" || key == "text" || key == "value" {
        if let Some(bind) = &node.state.bind {
            if let Some(val) = resolve_state_ref(bind, rt) {
                return Some(value_to_string(val));
            }
        }
    }
    let val = node.props.get(key)?;
    if let Some(s) = val.as_str() {
        if s.starts_with("$state.") || s.starts_with("$computed.") {
            return Some(
                resolve_state_ref(s, rt)
                    .map(value_to_string)
                    .unwrap_or_default(),
            );
        }
    }
    Some(value_to_string(val))
}

fn value_to_string(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        other => other.to_string(),
    }
}

fn truncate_to_width(text: &str, max_width: usize) -> String {
    use unicode_width::UnicodeWidthChar;
    if UnicodeWidthStr::width(text) <= max_width {
        return text.to_owned();
    }
    if max_width == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut used = 0usize;
    let limit = max_width.saturating_sub(1);
    for ch in text.chars() {
        let w = ch.width().unwrap_or(0);
        if used + w > limit {
            break;
        }
        out.push(ch);
        used += w;
    }
    out.push('…');
    out
}

/// Partition consecutive items without changing their logical focus order.
fn wrap_ranges(widths: &[u16], available: u16, gap: u16) -> Vec<std::ops::Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0;
    let mut used = 0u16;
    for (index, &width) in widths.iter().enumerate() {
        let next = used
            .saturating_add(if index == start { 0 } else { gap })
            .saturating_add(width);
        if index > start && next > available {
            ranges.push(start..index);
            start = index;
            used = width;
        } else {
            used = next;
        }
    }
    if start < widths.len() {
        ranges.push(start..widths.len());
    }
    ranges
}

fn wrap_basis(child: &ComponentSpec, available: u16) -> u16 {
    let natural = intrinsic_width(child, available);
    let size = child
        .layout
        .flex_basis
        .as_ref()
        .or(child.layout.width.as_ref());
    let width = match size {
        Some(SizeConstraint::Auto) | None => natural,
        Some(size) => {
            let constraint = size.to_ratatui(available);
            if matches!(constraint, Constraint::Fill(_)) {
                natural
            } else {
                Layout::default()
                    .direction(Direction::Horizontal)
                    .flex(Flex::Start)
                    .constraints([constraint])
                    .split(Rect::new(0, 0, available, 1))[0]
                    .width
            }
        }
    };
    width
        .max(child.layout.min_width.unwrap_or(0))
        .min(child.layout.max_width.unwrap_or(available))
        .min(available)
}

#[allow(clippy::too_many_arguments)]
fn render_wrapped_rows(
    frame: &mut Frame<'_>,
    area: Rect,
    node: &ComponentSpec,
    inherited: Style,
    gap: u16,
    base_theme: ThemeName,
    support: ColorSupport,
    rt: &mut UiRuntimeState,
    cursor: &mut usize,
) {
    let horizontal_gap = node.layout.column_gap.unwrap_or(gap);
    let vertical_gap = node.layout.row_gap.unwrap_or(gap);
    let visible: Vec<_> = node
        .children
        .iter()
        .enumerate()
        .filter(|(_, child)| is_visible(child, rt))
        .collect();
    let widths: Vec<_> = visible
        .iter()
        .map(|(_, child)| wrap_basis(child, area.width))
        .collect();
    let ranges = wrap_ranges(&widths, area.width, horizontal_gap);
    if ranges.is_empty() {
        *cursor += node
            .children
            .iter()
            .map(UiRuntimeState::count_focusables)
            .sum::<usize>();
        return;
    }
    let heights: Vec<_> = ranges
        .iter()
        .map(|range| {
            range
                .clone()
                .map(|i| intrinsic_height(visible[i].1, widths[i]))
                .max()
                .unwrap_or(1)
        })
        .collect();
    let reverse = matches!(
        node.layout.flex_wrap,
        Some(crate::ir::FlexWrap::WrapReverse)
    );
    let mut tracks = heights;
    if reverse {
        tracks.reverse();
    }
    let regions = Layout::default()
        .direction(Direction::Vertical)
        .spacing(vertical_gap)
        .flex(node.layout.align_content.map_or(Flex::Start, Into::into))
        .constraints(tracks.into_iter().map(Constraint::Length))
        .split(area);
    let mut previous = 0;
    for (line, range) in ranges.iter().enumerate() {
        let first = visible[range.start].0;
        let last = visible[range.end - 1].0;
        for child in &node.children[previous..first] {
            *cursor += UiRuntimeState::count_focusables(child);
        }
        // Preserve hidden children and original traversal order inside each line.
        let mut row = node.clone();
        row.layout.flex_wrap = None;
        row.layout.sizes.clear();
        row.children = node.children[first..=last].to_vec();
        for child in &mut row.children {
            if child.layout.width.is_none() && child.layout.flex_basis.is_none() {
                child.layout.width = Some(SizeConstraint::Fixed(wrap_basis(child, area.width)));
            }
        }
        let index = if reverse {
            ranges.len() - 1 - line
        } else {
            line
        };
        render_linear(
            frame,
            regions[index],
            &row,
            Direction::Horizontal,
            inherited,
            horizontal_gap,
            base_theme,
            support,
            rt,
            cursor,
        );
        previous = last + 1;
    }
    for child in &node.children[previous..] {
        *cursor += UiRuntimeState::count_focusables(child);
    }
}

/// Distribute integer terminal cells with bounded weighted shares.
fn distribute_flex(items: &[(u16, u16, u16, u16, u16)], budget: u16) -> Vec<u16> {
    let mut sizes: Vec<_> = items.iter().map(|item| item.0).collect();
    let total: u64 = sizes.iter().map(|&size| u64::from(size)).sum();
    let grow = total < u64::from(budget);
    let mut remaining = total.abs_diff(u64::from(budget));
    // Each pass either consumes cells or removes a saturated item.
    while remaining > 0 {
        let weights: Vec<u64> = items
            .iter()
            .zip(&sizes)
            .map(|(&(basis, min, max, g, s), &size)| {
                if grow && size < max {
                    u64::from(g)
                } else if !grow && size > min {
                    u64::from(s) * u64::from(basis)
                } else {
                    0
                }
            })
            .collect();
        let sum: u64 = weights.iter().sum();
        if sum == 0 {
            break;
        }
        let round = remaining;
        for (index, &weight) in weights.iter().enumerate() {
            if weight == 0 || remaining == 0 {
                continue;
            }
            let (_, min, max, _, _) = items[index];
            let capacity = if grow {
                max - sizes[index]
            } else {
                sizes[index] - min
            };
            let share = ((u128::from(round) * u128::from(weight)) / u128::from(sum))
                .max(1)
                .min(u128::from(remaining))
                .min(u128::from(capacity)) as u16;
            if grow {
                sizes[index] += share;
            } else {
                sizes[index] -= share;
            }
            remaining -= u64::from(share);
        }
    }
    sizes
}

/// Measure the natural width of static text and nested linear containers.
fn intrinsic_width(node: &ComponentSpec, available: u16) -> u16 {
    if let Some(SizeConstraint::Fixed(width)) = node.layout.width {
        return width.min(available);
    }
    // Resolve the same style used by rendering; borrow the tree rather than cloning it.
    let Ok(style) = ResolvedStyle::resolve(
        &node.style,
        Style::default(),
        ThemeName::Default,
        ColorSupport::TrueColor,
    ) else {
        return available;
    };
    let (_, right, _, left) = node.layout.padding.unwrap_or(style.padding).edges();
    let (_, mr, _, ml) = node.layout.margin.unwrap_or(style.margin).edges();
    let borders = if style.border == BorderStyleKind::None {
        0
    } else {
        u16::from(style.borders.intersects(Borders::LEFT))
            + u16::from(style.borders.intersects(Borders::RIGHT))
    };
    let chrome = left
        .saturating_add(right)
        .saturating_add(ml)
        .saturating_add(mr)
        .saturating_add(borders);
    let inner = available.saturating_sub(chrome);
    let content = match node.kind.as_str() {
        "text" => {
            let text = prop_str(node, "content")
                .or_else(|| prop_str(node, "text"))
                .unwrap_or_default();
            // Ratatui Text measures display cells, not UTF-8 bytes.
            u16::try_from(ratatui::text::Text::from(text).width()).unwrap_or(u16::MAX)
        }
        "row" => {
            let gap = style.gap_override.or(node.layout.gap).unwrap_or(0);
            let count = u16::try_from(node.children.len().saturating_sub(1)).unwrap_or(u16::MAX);
            node.children
                .iter()
                .fold(gap.saturating_mul(count), |sum, child| {
                    sum.saturating_add(intrinsic_width(child, inner))
                })
        }
        "column" | "stack" => node
            .children
            .iter()
            .map(|child| intrinsic_width(child, inner))
            .max()
            .unwrap_or(0),
        _ => inner,
    };
    content
        .saturating_add(chrome)
        .max(node.layout.min_width.unwrap_or(0))
        .min(node.layout.max_width.unwrap_or(available))
        .min(available)
}

/// Use native Ratatui constraints and Flex to place a child on the cross axis.
fn cross_rect(
    area: Rect,
    child: &ComponentSpec,
    direction: Direction,
    parent: Option<crate::ir::CrossAlign>,
) -> Rect {
    use crate::ir::CrossAlign;
    let align = child
        .layout
        .align_self
        .or(parent)
        .unwrap_or(CrossAlign::Stretch);
    let ratio = child
        .layout
        .aspect_ratio
        .as_deref()
        .and_then(crate::ir::parse_aspect_ratio);
    if align == CrossAlign::Stretch && ratio.is_none() {
        return area;
    }
    let (axis, available, explicit, min, max) = if direction == Direction::Horizontal {
        (
            Direction::Vertical,
            area.height,
            child.layout.height.as_ref(),
            child.layout.min_height,
            child.layout.max_height,
        )
    } else {
        (
            Direction::Horizontal,
            area.width,
            child.layout.width.as_ref(),
            child.layout.min_width,
            child.layout.max_width,
        )
    };
    let natural = if axis == Direction::Vertical {
        intrinsic_height(child, area.width)
    } else {
        intrinsic_width(child, available)
    };
    let natural = ratio.map_or(natural, |(w, h)| {
        let (main, numerator, denominator) = if axis == Direction::Vertical {
            (area.width, h, w)
        } else {
            (area.height, w, h)
        };
        u16::try_from((u32::from(main) * u32::from(numerator)).div_ceil(u32::from(denominator)))
            .unwrap_or(u16::MAX)
    });
    let constraint = explicit
        .filter(|size| !matches!(size, SizeConstraint::Auto))
        .map_or(Constraint::Length(natural), |size| {
            size.to_ratatui(available)
        });
    let measured = Layout::default()
        .direction(axis)
        .flex(ratatui::layout::Flex::Start)
        .constraints([constraint])
        .split(area)[0];
    let size = if axis == Direction::Vertical {
        measured.height
    } else {
        measured.width
    };
    let size = size
        .max(min.unwrap_or(0))
        .min(max.unwrap_or(available))
        .min(available);
    let flex = match align {
        CrossAlign::Start => ratatui::layout::Flex::Start,
        CrossAlign::Center => ratatui::layout::Flex::Center,
        CrossAlign::End => ratatui::layout::Flex::End,
        CrossAlign::Stretch => ratatui::layout::Flex::Start,
    };
    Layout::default()
        .direction(axis)
        .flex(flex)
        .constraints([Constraint::Length(size)])
        .split(area)[0]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::LayoutProps;
    use crate::style::StyleProps;

    #[test]
    fn wrapping_partitions_consecutive_items() {
        assert_eq!(wrap_ranges(&[10, 10, 10], 21, 1), vec![0..2, 2..3]);
        assert_eq!(wrap_ranges(&[30, 5], 10, 1), vec![0..1, 1..2]);
        assert!(wrap_ranges(&[], 10, 1).is_empty());
        assert_eq!(crate::ir::parse_aspect_ratio("2/1"), Some((2, 1)));
        assert_eq!(crate::ir::parse_aspect_ratio("0/1"), None);
    }

    #[test]
    fn weighted_flex_respects_bounds() {
        assert_eq!(
            distribute_flex(&[(0, 0, 60, 1, 1), (0, 0, 60, 2, 1)], 30),
            vec![10, 20]
        );
        assert_eq!(
            distribute_flex(&[(20, 0, 40, 0, 1), (20, 0, 40, 0, 1)], 20),
            vec![10, 10]
        );
        assert_eq!(
            distribute_flex(&[(0, 0, 5, 1, 1), (0, 0, 40, 1, 1)], 30),
            vec![5, 25]
        );
    }

    #[test]
    fn intrinsic_width_measures_unicode_and_bounds() {
        let mut node = ComponentSpec::new("text").with_prop("content", Value::from("界界"));
        assert_eq!(intrinsic_width(&node, 20), 4);
        assert_eq!(intrinsic_width(&node, 2), 2);
        node.layout.min_width = Some(8);
        assert_eq!(intrinsic_width(&node, 20), 8);
        node.layout.max_width = Some(9);
        assert_eq!(intrinsic_width(&node, 6), 6);
    }

    #[test]
    fn text_measurement_respects_overflow_and_saturates() {
        assert_eq!(text_intrinsic_rows("abcdefgh", 4, false), 1);
        assert_eq!(text_intrinsic_rows("abcdefgh", 4, true), 2);
        assert_eq!(text_intrinsic_rows("界界界", 2, true), 3);
        assert_eq!(text_intrinsic_rows("a\nb\n", 4, false), 3);
        assert_eq!(
            text_intrinsic_rows(&"x\n".repeat(70_000), 1, false),
            u16::MAX
        );
    }

    #[test]
    fn responsive_grid_tracks_and_intrinsic_rows() {
        let mut grid = ComponentSpec::new("grid").with_children(
            ["Alpha", "Beta", "Gamma", "Delta"]
                .into_iter()
                .map(|name| ComponentSpec::new("text").with_prop("content", Value::from(name)))
                .collect(),
        );
        grid.layout.columns = Some(4);
        grid.layout.min_column_width = Some(12);
        grid.layout.gap = Some(1);
        assert_eq!(grid_columns(&grid, 12, 1), 1);
        assert_eq!(grid_columns(&grid, 25, 1), 2);
        assert_eq!(grid_columns(&grid, 80, 1), 4);
        assert_eq!(intrinsic_height(&grid, 25), 3);
    }

    #[test]
    fn fixed_grid_tracks_define_natural_viewport_height() {
        let mut grid = ComponentSpec::new("grid").with_children(
            (0..4)
                .map(|_| {
                    let mut child =
                        ComponentSpec::new("text").with_prop("content", Value::from("Orb"));
                    child.style.border = Some(BorderStyleKind::Rounded);
                    child
                })
                .collect(),
        );
        grid.layout.columns = Some(2);
        grid.layout.gap = Some(1);
        for (policy, expected) in [
            (SizeConstraint::Auto, 7),
            (SizeConstraint::Fixed(4), 9),
            (SizeConstraint::Fixed(2), 5),
        ] {
            grid.layout.auto_rows = Some(policy);
            assert_eq!(intrinsic_height(&grid, 40), expected);
        }
    }

    #[test]
    fn unicode_snapshot_respects_terminal_width() {
        let node = ComponentSpec::new("text").with_prop("content", Value::from("🦀 界 hello"));
        let mut root = ComponentSpec::new("column").with_child(node);
        root.style.border = Some(BorderStyleKind::Rounded);
        let doc = AppDocument::from_component(root);
        let out = render_static(&doc, 20, 4, false, ColorSupport::NoColor).unwrap();
        assert!(out.contains("🦀"));
        assert!(out.lines().all(|line| UnicodeWidthStr::width(line) <= 20));
    }

    #[test]
    fn monochrome_gauges_preserve_native_label_semantics() {
        for kind in ["gauge", "line_gauge"] {
            for pct in [0, 50, 100] {
                let labeled = ComponentSpec::new(kind)
                    .with_prop("value", Value::from(pct))
                    .with_prop("label", Value::from("Build"));
                let labeled_doc = AppDocument::from_component(labeled);
                let labeled_out =
                    render_static(&labeled_doc, 32, 1, false, ColorSupport::NoColor).unwrap();

                // A supplied native label replaces the automatic percentage.
                assert!(labeled_out.contains("Build"));
                assert!(!labeled_out.contains(&format!("Build · {pct}%")));
                assert!(UnicodeWidthStr::width(labeled_out.as_str()) <= 32);

                let unlabeled = ComponentSpec::new(kind).with_prop("value", Value::from(pct));
                let unlabeled_doc = AppDocument::from_component(unlabeled);
                let unlabeled_out =
                    render_static(&unlabeled_doc, 32, 1, false, ColorSupport::NoColor).unwrap();

                // Without a label, preserve the native percentage affordance.
                assert!(unlabeled_out.contains(&format!("{pct}%")));
                assert!(UnicodeWidthStr::width(unlabeled_out.as_str()) <= 32);
            }
        }
    }

    #[test]
    fn deselected_tabs_activate_from_navigation_direction() {
        let tabs = ComponentSpec::new("tabs")
            .with_prop("titles", serde_json::json!(["One", "Two", "Three"]))
            .with_prop("selected", Value::Null);
        let doc = AppDocument::from_component(tabs);
        let mut rt = UiRuntimeState::from_document(&doc);

        assert!(!rt.selection_active[0]);
        assert!(rt.move_selection(1));
        assert!(rt.selection_active[0]);
        assert_eq!(rt.selections[0], 0);

        let tabs = ComponentSpec::new("tabs")
            .with_prop("titles", serde_json::json!(["One", "Two", "Three"]))
            .with_prop("selected", Value::Null);
        let doc = AppDocument::from_component(tabs);
        let mut rt = UiRuntimeState::from_document(&doc);

        assert!(rt.move_selection(-1));
        assert_eq!(rt.selections[0], 2);
    }

    #[test]
    fn list_navigation_follows_visual_direction() {
        let normal = ComponentSpec::new("list")
            .with_prop("items", serde_json::json!(["Alpha", "Beta", "Gamma"]))
            .with_prop("selected", Value::from(1));
        let normal_doc = AppDocument::from_component(normal);
        let mut normal_rt = UiRuntimeState::from_document(&normal_doc);

        // Down moves from Beta to Gamma when visual and logical order match.
        normal_rt.move_selection(1);
        assert_eq!(normal_rt.selections[0], 2);
        normal_rt.move_selection(-1);
        assert_eq!(normal_rt.selections[0], 1);

        let reversed = ComponentSpec::new("list")
            .with_prop("items", serde_json::json!(["Alpha", "Beta", "Gamma"]))
            .with_prop("selected", Value::from(1))
            .with_prop("direction", Value::from("bottom-to-top"));
        let reversed_doc = AppDocument::from_component(reversed);
        let mut reversed_rt = UiRuntimeState::from_document(&reversed_doc);

        // Ratatui renders Gamma, Beta, Alpha from top to bottom. Therefore
        // visually moving Down from Beta must select Alpha (logical index 0).
        reversed_rt.move_selection(1);
        assert_eq!(reversed_rt.selections[0], 0);

        // Moving Up returns to Beta and then Gamma (logical index 2).
        reversed_rt.move_selection(-1);
        assert_eq!(reversed_rt.selections[0], 1);
        reversed_rt.move_selection(-1);
        assert_eq!(reversed_rt.selections[0], 2);
    }

    #[test]
    fn page_scroll_clamps_and_tracks_edges() {
        let mut scroll = 0;
        assert_eq!(max_page_scroll(100, 24), 76);
        assert!(move_page_scroll(&mut scroll, 10, 76));
        assert_eq!(scroll, 10);
        assert!(move_page_scroll(&mut scroll, 1000, 76));
        assert_eq!(scroll, 76);
        assert!(!move_page_scroll(&mut scroll, 1, 76));
        assert!(move_page_scroll(&mut scroll, -1000, 76));
        assert_eq!(scroll, 0);
    }

    #[test]
    fn interactive_page_keeps_natural_height_when_viewport_shrinks() {
        let mut root = ComponentSpec::new("column");
        root.layout.gap = Some(1);
        root.children = (0..8)
            .map(|index| {
                let mut child = ComponentSpec::new("text")
                    .with_prop("content", Value::from(format!("Panel {index}")));
                child.layout.height = Some(SizeConstraint::Fixed(4));
                child
            })
            .collect();

        let natural = intrinsic_height(&root, 40);
        assert!(natural > 12);
        assert_eq!(interactive_page_height(&root, 40, 12), natural);
        assert_eq!(interactive_page_height(&root, 40, natural + 5), natural + 5);
    }
    #[test]
    fn rejects_excessive_static_viewport() {
        let doc = AppDocument::from_component(ComponentSpec::new("text"));
        assert!(render_static(&doc, 2000, 2000, false, ColorSupport::NoColor).is_err());
    }

    #[test]
    fn renders_nested_composition_deterministically_at_multiple_sizes() {
        let mut ws =
            ComponentSpec::new("text").with_prop("content", Value::String("Workspace".into()));
        ws.style.bold = Some(true);

        let mut explorer =
            ComponentSpec::new("text").with_prop("content", Value::String("Explorer".into()));
        explorer.layout.width = Some(SizeConstraint::Percent(30));

        let mut editor =
            ComponentSpec::new("text").with_prop("content", Value::String("Editor".into()));
        editor.layout.width = Some(SizeConstraint::Fill(1));

        let mut row = ComponentSpec::new("row").with_children(vec![explorer, editor]);
        row.layout.gap = Some(1);

        let mut ready =
            ComponentSpec::new("text").with_prop("content", Value::String("Ready".into()));
        ready.style.fg = Some("muted".into());

        let col = ComponentSpec::new("column").with_children(vec![ws, row, ready]);
        let doc = AppDocument::from_component(col);

        let rendered = render_static(&doc, 40, 6, false, ColorSupport::TrueColor).unwrap();
        assert!(rendered.contains("Workspace"));
        assert!(rendered.contains("Explorer"));
        assert!(rendered.contains("Editor"));
        assert!(rendered.contains("Ready"));
    }

    #[test]
    fn zero_sized_and_tiny_terminals_never_panic() {
        let gauge = ComponentSpec::new("gauge").with_prop("value", Value::from(75));
        let mut grid = ComponentSpec::new("grid").with_children(vec![
            ComponentSpec::new("text").with_prop("content", Value::from("A")),
            gauge,
            ComponentSpec::new("sparkline").with_prop("data", serde_json::json!([1, 5, 2, 9])),
        ]);
        grid.layout = LayoutProps {
            columns: Some(2),
            margin: Some(crate::style::SpacingSpec::Uniform(2)),
            ..Default::default()
        };
        grid.style = StyleProps {
            border: Some(BorderStyleKind::Rounded),
            padding: Some(crate::style::SpacingSpec::Uniform(1)),
            ..Default::default()
        };
        let doc = AppDocument::from_component(grid);

        for (w, h) in [(0, 0), (1, 1), (2, 2), (5, 3), (10, 5), (80, 24)] {
            let out = render_static(&doc, w, h, false, ColorSupport::Ansi16).unwrap();
            assert!(out.lines().count() <= usize::from(h.max(1)));
        }
    }

    #[test]
    fn renders_all_ratatui_second_group_widgets() {
        let mut bar = ComponentSpec::new("bar_chart");
        bar.props.insert(
            "bars".into(),
            serde_json::json!([{"label": "A", "value": 10}, {"label": "B", "value": 20}]),
        );

        let mut chart = ComponentSpec::new("chart");
        chart.props.insert(
            "datasets".into(),
            serde_json::json!([{"name": "cpu", "kind": "line", "points": [[0, 1], [5, 8], [10, 4]]}]),
        );

        let mut cal = ComponentSpec::new("calendar");
        cal.props.insert("year".into(), Value::from(2026));
        cal.props.insert("month".into(), Value::from(11));

        let mut canvas = ComponentSpec::new("canvas");
        canvas.props.insert(
            "shapes".into(),
            serde_json::json!([
                {"type": "rectangle", "x": 10, "y": 10, "width": 40, "height": 40},
                {"type": "circle", "x": 50, "y": 50, "radius": 20}
            ]),
        );

        let fill = ComponentSpec::new("fill").with_prop("symbol", Value::from("·"));
        let line_gauge = ComponentSpec::new("line_gauge").with_prop("value", Value::from(50));

        let root = ComponentSpec::new("column")
            .with_children(vec![bar, chart, cal, canvas, fill, line_gauge]);
        let doc = AppDocument::from_component(root);
        let rendered = render_static(&doc, 80, 48, false, ColorSupport::TrueColor).unwrap();
        assert!(rendered.contains("November 2026"));
        assert!(rendered.contains("50%"));
    }
}
