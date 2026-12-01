//! CLI entry points for composable primitives, layout containers, and Ratatui widgets.
//!
//! Every command constructs a [`ComponentSpec`] in the shared IR and either
//! emits single-line NDJSON (`--emit`) or renders via [`crate::layout_engine`].

use std::{io, path::PathBuf};

use clap::Args;
use serde_json::{json, Value};

use crate::{
    composition,
    ir::{
        AppDocument, ComponentSpec, JustifyKind, LayoutDirection, OverflowMode, SizeConstraint,
        VisibilitySpec,
    },
    layout_engine::{self, ViewportMode},
    style::{
        AlignKind, BorderSides, BorderStyleKind, ColorSupport, SpacingSpec, StyleProps,
        StyleVariant, ThemeName,
    },
    write_stdout,
};

/// Shared style flags attached to every composable widget and layout command.
#[derive(Debug, Clone, Default, Args)]
pub struct CommonStyleArgs {
    /// Stable component identifier for focus, bindings, and diagnostics.
    #[arg(long)]
    pub id: Option<String>,
    /// Stable key for reconciliation and state preservation.
    #[arg(long)]
    pub key: Option<String>,
    /// Foreground color or semantic token (primary, success, warning, destructive, info, muted, #RRGGBB, ansi:N).
    #[arg(long)]
    pub fg: Option<String>,
    /// Background color or semantic token.
    #[arg(long)]
    pub bg: Option<String>,
    /// Apply bold text modifier.
    #[arg(long)]
    pub bold: bool,
    /// Apply italic text modifier.
    #[arg(long)]
    pub italic: bool,
    /// Apply dim text modifier.
    #[arg(long)]
    pub dim: bool,
    /// Apply underline text modifier.
    #[arg(long)]
    pub underline: bool,
    /// Apply reverse video modifier.
    #[arg(long)]
    pub reverse: bool,
    /// Border style (none, plain, rounded, double, thick, quadrant-inside, quadrant-outside).
    #[arg(long)]
    pub border: Option<String>,
    /// Border sides (all, none, top, bottom, left, right, horizontal, vertical, or comma-separated).
    #[arg(long)]
    pub borders: Option<String>,
    /// Border color or semantic token.
    #[arg(long)]
    pub border_color: Option<String>,
    /// Title rendered on the top border.
    #[arg(long)]
    pub border_title: Option<String>,
    /// Border title alignment (left, center, right).
    #[arg(long)]
    pub title_align: Option<String>,
    /// Inner padding: N, V,H, or T,R,B,L.
    #[arg(long)]
    pub padding: Option<String>,
    /// Outer margin: N, V,H, or T,R,B,L.
    #[arg(long)]
    pub margin: Option<String>,
    /// Content alignment (left, center, right).
    #[arg(long)]
    pub align: Option<String>,
    /// Theme preset (default, graphite, minimal, nord, dracula, gruvbox, monochrome).
    #[arg(long)]
    pub theme: Option<String>,
    /// Semantic style variant (default, primary, secondary, outline, ghost, destructive, success, warning, info, muted).
    #[arg(long)]
    pub variant: Option<String>,
    /// Utility classes such as "fg-success bold px-2" (repeatable).
    #[arg(long = "class", action = clap::ArgAction::Append)]
    pub class: Vec<String>,
}

/// Shared layout flags attached to every composable widget and layout command.
#[derive(Debug, Clone, Default, Args)]
pub struct CommonLayoutArgs {
    /// Width-to-height ratio, for example 2/1.
    #[arg(long)]
    pub aspect_ratio: Option<String>,
    /// Weight for distributing remaining main-axis cells.
    #[arg(long)]
    pub flex_grow: Option<u16>,
    /// Weight for reducing the initial main-axis size.
    #[arg(long)]
    pub flex_shrink: Option<u16>,
    /// Initial main-axis size before distributing free space.
    #[arg(long)]
    pub flex_basis: Option<String>,
    /// Override the parent cross-axis alignment.
    #[arg(long, value_parser = ["stretch", "start", "center", "end"])]
    pub align_self: Option<String>,
    /// Width constraint (e.g. 20, 30%, 1fr, min(10), max(40), 2/3, auto).
    #[arg(long)]
    pub width: Option<String>,
    /// Height constraint (e.g. 5, 50%, 1fr, min(3), max(20), auto).
    #[arg(long)]
    pub height: Option<String>,
    /// Minimum width in cells.
    #[arg(long)]
    pub min_width: Option<u16>,
    /// Minimum height in rows.
    #[arg(long)]
    pub min_height: Option<u16>,
    /// Maximum width in cells.
    #[arg(long)]
    pub max_width: Option<u16>,
    /// Maximum height in rows.
    #[arg(long)]
    pub max_height: Option<u16>,
    /// Overflow mode (clip, wrap, scroll, ellipsis).
    #[arg(long)]
    pub overflow: Option<String>,
    /// Conditional visibility (true, false, or $state.path).
    #[arg(long)]
    pub visible: Option<String>,
}

/// Shared execution mode flags for `--emit`, `--render`, and static snapshots.
#[derive(Debug, Clone, Default, Args)]
pub struct CommonModeArgs {
    /// Emit compact single-line JSON component definition to stdout.
    #[arg(long, conflicts_with = "render")]
    pub emit: bool,
    /// Render the component or composed NDJSON tree (default when --emit is omitted).
    #[arg(long)]
    pub render: bool,
    /// Render deterministically to stdout without opening an interactive terminal.
    #[arg(long = "static")]
    pub static_render: bool,
    /// Include ANSI color escape sequences in --static output.
    #[arg(long)]
    pub ansi: bool,
    /// Viewport sizing mode: inline, fixed:N, fullscreen, or auto.
    #[arg(long, default_value = "auto")]
    pub viewport: String,
    /// Do not read NDJSON child components from stdin.
    #[arg(long)]
    pub no_stdin: bool,
}

#[derive(Debug, Clone, Args)]
pub struct TextArgs {
    /// Text content to render.
    #[arg(value_name = "TEXT", default_value = "")]
    pub content: String,
    /// Rich Line JSON object. Repeat to build a multi-line Paragraph from styled spans.
    #[arg(long = "line-json", action = clap::ArgAction::Append, value_name = "JSON")]
    pub line_json: Vec<String>,
    /// Wrap lines inside the available width.
    #[arg(long)]
    pub wrap: bool,
    /// Trim leading whitespace on wrapped continuation lines.
    #[arg(long)]
    pub wrap_trim: bool,
    /// Native Paragraph vertical scroll offset.
    #[arg(long, default_value_t = 0)]
    pub scroll_y: u16,
    /// Native Paragraph horizontal scroll offset.
    #[arg(long, default_value_t = 0)]
    pub scroll_x: u16,
    /// Bind content to a state path such as $state.status.
    #[arg(long)]
    pub bind: Option<String>,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct ContainerArgs {
    #[arg(long, value_parser = ["nowrap", "wrap", "wrap-reverse"])]
    pub flex_wrap: Option<String>,
    #[arg(long, value_parser = ["legacy", "start", "center", "end", "space-between", "space-around", "space-evenly"])]
    pub align_content: Option<String>,
    #[arg(long, value_parser = ["stretch", "start", "center", "end"])]
    pub align_items: Option<String>,
    #[arg(long)]
    pub row_gap: Option<u16>,
    #[arg(long)]
    pub column_gap: Option<u16>,
    /// Optional JSON/YAML document path instead of stdin NDJSON children.
    #[arg(long)]
    pub file: Option<PathBuf>,
    /// Gap in terminal cells between children.
    #[arg(long)]
    pub gap: Option<u16>,
    /// Native Ratatui flex distribution along the main axis.
    #[arg(long, value_parser = ["legacy", "start", "center", "end", "space-between", "space-around", "space-evenly"])]
    pub justify: Option<String>,
    /// Container title (for block/panel).
    #[arg(long)]
    pub title: Option<String>,
    /// Default position for the simple title.
    #[arg(long, default_value = "top", value_parser = ["top", "bottom"])]
    pub title_position: String,
    /// Rich block title JSON. Repeat for multiple independently aligned/positioned titles.
    #[arg(long = "title-json", action = clap::ArgAction::Append, value_name = "JSON")]
    pub title_json: Vec<String>,
    /// Simple title foreground color.
    #[arg(long)]
    pub title_fg: Option<String>,
    /// Simple title background color.
    #[arg(long)]
    pub title_bg: Option<String>,
    /// Layout direction override (row, column).
    #[arg(long)]
    pub direction: Option<String>,
    /// Number of columns (for grid).
    #[arg(long)]
    pub columns: Option<u16>,
    /// Minimum responsive grid track width in terminal cells.
    #[arg(long)]
    pub min_column_width: Option<u16>,
    /// Grid row sizing: auto, fixed cells, or a flexible constraint.
    #[arg(long)]
    pub auto_rows: Option<String>,
    /// Grid column template constraints (comma-separated, e.g. 20%,1fr).
    #[arg(long, value_delimiter = ',')]
    pub template_columns: Vec<String>,
    /// Child split constraints (comma-separated, e.g. 30%,1fr).
    #[arg(long, value_delimiter = ',')]
    pub sizes: Vec<String>,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct SpacerArgs {
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct SeparatorArgs {
    /// Direction: row (horizontal) or column (vertical).
    #[arg(long)]
    pub direction: Option<String>,
    /// Repeated glyph used for the line.
    #[arg(long)]
    pub symbol: Option<String>,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct GaugeArgs {
    /// Symbol used for the filled portion of a line gauge.
    #[arg(long)]
    pub filled_symbol: Option<String>,
    /// Symbol used for the unfilled portion of a line gauge.
    #[arg(long)]
    pub unfilled_symbol: Option<String>,
    /// Foreground color of the filled portion.
    #[arg(long)]
    pub filled_color: Option<String>,
    /// Background color of the filled portion.
    #[arg(long)]
    pub filled_bg: Option<String>,
    /// Foreground color of the unfilled portion (line-gauge only).
    #[arg(long)]
    pub unfilled_color: Option<String>,
    /// Background color of the unfilled portion (line-gauge only).
    #[arg(long)]
    pub unfilled_bg: Option<String>,
    /// Full native Style JSON for the filled portion.
    #[arg(long, value_name = "JSON")]
    pub filled_style_json: Option<String>,
    /// Full native Style JSON for the unfilled portion (line-gauge only).
    #[arg(long, value_name = "JSON")]
    pub unfilled_style_json: Option<String>,
    /// Fractional progress between zero and one.
    #[arg(long, conflicts_with = "value")]
    pub ratio: Option<f64>,
    /// Use native fractional Unicode blocks.
    #[arg(long)]
    pub use_unicode: bool,
    /// Percentage value from 0 to 100.
    #[arg(long, default_value_t = 0)]
    pub value: u16,
    /// Optional plain label. Native percentage rendering is used when omitted.
    #[arg(long)]
    pub label: Option<String>,
    /// Rich native label JSON. Gauge uses a Span; line-gauge uses a Line.
    #[arg(long, value_name = "JSON")]
    pub label_json: Option<String>,
    /// Bind gauge value to a state path such as $state.progress.
    #[arg(long)]
    pub bind: Option<String>,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct ListWidgetArgs {
    /// List item labels.
    #[arg(value_name = "ITEM")]
    pub items: Vec<String>,
    /// Rich ListItem JSON object. Repeat for independently styled/multi-line items.
    #[arg(long = "item-json", action = clap::ArgAction::Append, value_name = "JSON")]
    pub item_json: Vec<String>,
    /// Enable multi-select markers.
    #[arg(long)]
    pub multi: bool,
    /// Initially selected index.
    #[arg(long)]
    pub selected: Option<usize>,
    /// Message shown when the list is empty.
    #[arg(long)]
    pub empty_text: Option<String>,
    /// Render top-to-bottom or bottom-to-top.
    #[arg(long, default_value = "top-to-bottom", value_parser = ["top-to-bottom", "bottom-to-top"])]
    pub direction: String,
    /// Native selection prefix.
    #[arg(long, default_value = "❯ ")]
    pub highlight_symbol: String,
    /// When Ratatui reserves space for the selection prefix.
    #[arg(long, default_value = "always", value_parser = ["always", "when-selected", "never"])]
    pub highlight_spacing: String,
    /// Repeat the highlight symbol across multi-line items.
    #[arg(long)]
    pub repeat_highlight_symbol: bool,
    /// Number of neighboring items Ratatui should try to keep visible.
    #[arg(long, default_value_t = 0)]
    pub scroll_padding: usize,
    /// Selected item foreground color or semantic token.
    #[arg(long)]
    pub highlight_fg: Option<String>,
    /// Selected item background color or semantic token.
    #[arg(long)]
    pub highlight_bg: Option<String>,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct TabsArgs {
    /// Selected tab foreground color.
    #[arg(long)]
    pub highlight_fg: Option<String>,
    /// Selected tab background color.
    #[arg(long)]
    pub highlight_bg: Option<String>,
    /// Full native Style JSON for the selected tab.
    #[arg(long, value_name = "JSON")]
    pub highlight_style_json: Option<String>,
    /// Custom native tab separator.
    #[arg(long)]
    pub divider: Option<String>,
    /// Rich Span JSON for the divider.
    #[arg(long, value_name = "JSON")]
    pub divider_json: Option<String>,
    /// Text before each tab title.
    #[arg(long)]
    pub padding_left: Option<String>,
    /// Rich Line JSON for left padding.
    #[arg(long, value_name = "JSON")]
    pub padding_left_json: Option<String>,
    /// Text after each tab title.
    #[arg(long)]
    pub padding_right: Option<String>,
    /// Rich Line JSON for right padding.
    #[arg(long, value_name = "JSON")]
    pub padding_right_json: Option<String>,
    /// Plain tab titles.
    #[arg(value_name = "TITLE")]
    pub titles: Vec<String>,
    /// Rich tab title Line JSON. Repeat for independently styled titles.
    #[arg(long = "title-json", action = clap::ArgAction::Append, value_name = "JSON")]
    pub title_json: Vec<String>,
    /// Zero-based active tab index.
    #[arg(long, default_value_t = 0, conflicts_with = "no_selection")]
    pub selected: usize,
    /// Start with no selected tab, matching Tabs::select(None).
    #[arg(long)]
    pub no_selection: bool,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct SparklineArgs {
    /// Nullable samples. Prefer CSV: --samples 2,4,null,8. Repeated --sample remains supported.
    #[arg(
        long = "samples",
        visible_alias = "sample",
        value_delimiter = ',',
        action = clap::ArgAction::Append,
        conflicts_with = "data"
    )]
    pub samples: Vec<String>,
    /// Native bar symbol set.
    #[arg(long, value_parser = ["three-levels", "nine-levels"])]
    pub bar_set: Option<String>,
    /// Symbol rendered for an absent sample.
    #[arg(long)]
    pub absent_symbol: Option<String>,
    /// Foreground color rendered for an absent sample.
    #[arg(long)]
    pub absent_color: Option<String>,
    /// Sample rendering direction.
    #[arg(long, value_parser = ["left-to-right", "right-to-left"])]
    pub direction: Option<String>,
    /// Numeric sample values (comma-separated or repeated).
    #[arg(long, value_delimiter = ',')]
    pub data: Vec<u64>,
    /// Optional ceiling value.
    #[arg(long)]
    pub max: Option<u64>,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct BarChartArgs {
    /// Simple bars as CSV, for example --bars Build:12,Test:8.
    #[arg(
        long = "bars",
        visible_alias = "bar",
        value_delimiter = ',',
        action = clap::ArgAction::Append,
        value_name = "LABEL:VALUE"
    )]
    pub bars: Vec<String>,
    /// Rich bar JSON object. Repeat for per-bar text and styles.
    #[arg(long = "bar-json", action = clap::ArgAction::Append, value_name = "JSON")]
    pub bar_json: Vec<String>,
    /// Group shorthand, for example --group 'CI=Build:12,Test:8'.
    #[arg(long = "group", action = clap::ArgAction::Append, value_name = "LABEL=BARS")]
    pub groups: Vec<String>,
    /// Rich BarGroup JSON object. Repeat for group labels and styled bars.
    #[arg(long = "group-json", action = clap::ArgAction::Append, value_name = "JSON")]
    pub group_json: Vec<String>,
    /// Width of each bar in cells.
    #[arg(long, default_value_t = 3)]
    pub bar_width: u16,
    /// Gap between bars in cells.
    #[arg(long, default_value_t = 1)]
    pub bar_gap: u16,
    /// Gap between native BarGroup values.
    #[arg(long)]
    pub group_gap: Option<u16>,
    /// Native bar symbol set.
    #[arg(long, value_parser = ["three-levels", "nine-levels"])]
    pub bar_set: Option<String>,
    /// Default bar foreground color or semantic token.
    #[arg(long)]
    pub bar_color: Option<String>,
    /// Default value foreground color or semantic token.
    #[arg(long)]
    pub value_color: Option<String>,
    /// Default bar/group label foreground color or semantic token.
    #[arg(long)]
    pub label_color: Option<String>,
    /// Optional ceiling value.
    #[arg(long)]
    pub max: Option<u64>,
    /// Bar orientation: vertical or horizontal.
    #[arg(long, default_value = "vertical", value_parser = ["vertical", "horizontal"])]
    pub direction: String,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct ChartArgs {
    /// Points for the legacy single dataset as repeated X,Y pairs.
    #[arg(long = "point", value_name = "X,Y")]
    pub points: Vec<String>,
    /// Preferred CSV points for the single dataset, for example 0:1,1:3,2:2.
    #[arg(long = "points", value_name = "X:Y,...")]
    pub points_csv: Option<String>,
    /// Simple additional dataset, for example CPU=0:10,1:14,2:9.
    #[arg(long = "dataset", action = clap::ArgAction::Append, value_name = "NAME=POINTS")]
    pub datasets: Vec<String>,
    /// Rich dataset JSON object. Repeat for independent type, marker, color and area fill.
    #[arg(long = "dataset-json", action = clap::ArgAction::Append, value_name = "JSON")]
    pub dataset_json: Vec<String>,
    /// Dataset legend name for the single-dataset CLI surface.
    #[arg(long, default_value = "series")]
    pub name: String,
    /// Graph type for the single dataset.
    #[arg(long, default_value = "line", value_parser = ["line", "scatter", "bar", "area"])]
    pub kind: String,
    /// Marker for the single dataset: dot, block, bar, braille, half-block, quadrant, sextant, octant, or custom:X.
    #[arg(long, default_value = "braille")]
    pub marker: String,
    /// Dataset foreground color or semantic token.
    #[arg(long)]
    pub dataset_color: Option<String>,
    /// Y coordinate used as the fill baseline for area datasets.
    #[arg(long)]
    pub fill_to_y: Option<f64>,
    /// X axis title.
    #[arg(long)]
    pub x_title: Option<String>,
    /// Y axis title.
    #[arg(long)]
    pub y_title: Option<String>,
    /// X axis bounds as MIN,MAX.
    #[arg(long)]
    pub x_bounds: Option<String>,
    /// Y axis bounds as MIN,MAX.
    #[arg(long)]
    pub y_bounds: Option<String>,
    /// X axis labels as CSV.
    #[arg(long, value_delimiter = ',')]
    pub x_labels: Vec<String>,
    /// Y axis labels as CSV.
    #[arg(long, value_delimiter = ',')]
    pub y_labels: Vec<String>,
    /// X axis label alignment.
    #[arg(long, value_parser = ["left", "center", "right"])]
    pub x_labels_align: Option<String>,
    /// Y axis label alignment.
    #[arg(long, value_parser = ["left", "center", "right"])]
    pub y_labels_align: Option<String>,
    /// X axis line/label color.
    #[arg(long)]
    pub x_axis_color: Option<String>,
    /// Y axis line/label color.
    #[arg(long)]
    pub y_axis_color: Option<String>,
    /// X axis title color.
    #[arg(long)]
    pub x_title_color: Option<String>,
    /// Y axis title color.
    #[arg(long)]
    pub y_title_color: Option<String>,
    /// Legend position. Use hidden to disable it.
    #[arg(long, value_parser = ["hidden", "top", "top-left", "top-right", "left", "right", "bottom", "bottom-left", "bottom-right"])]
    pub legend_position: Option<String>,
    /// Native width constraint controlling automatic legend visibility.
    #[arg(long)]
    pub legend_width_constraint: Option<String>,
    /// Native height constraint controlling automatic legend visibility.
    #[arg(long)]
    pub legend_height_constraint: Option<String>,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct CalendarArgs {
    /// Year to display.
    #[arg(long, default_value_t = 2026)]
    pub year: i32,
    /// Month number (1-12).
    #[arg(long, default_value_t = 11)]
    pub month: u8,
    /// Reference day (1-31).
    #[arg(long, default_value_t = 1)]
    pub day: u8,
    /// Highlighted day numbers (comma-separated).
    #[arg(long, value_delimiter = ',')]
    pub highlights: Vec<u8>,
    /// Rich date event JSON object. Repeat for multiple independently styled dates.
    #[arg(long = "event-json", action = clap::ArgAction::Append, value_name = "JSON")]
    pub event_json: Vec<String>,
    /// Do not style the real current date.
    #[arg(long)]
    pub no_today: bool,
    /// Foreground color for today's date.
    #[arg(long)]
    pub today_color: Option<String>,
    /// Background color for today's date.
    #[arg(long)]
    pub today_bg: Option<String>,
    /// Foreground color used by legacy --highlights.
    #[arg(long)]
    pub highlight_color: Option<String>,
    /// Background color used by legacy --highlights.
    #[arg(long)]
    pub highlight_bg: Option<String>,
    /// Month header foreground color.
    #[arg(long)]
    pub month_color: Option<String>,
    /// Weekday header foreground color.
    #[arg(long)]
    pub weekdays_color: Option<String>,
    /// Adjacent-month day foreground color.
    #[arg(long)]
    pub surrounding_color: Option<String>,
    /// Hide month header.
    #[arg(long)]
    pub no_month: bool,
    /// Hide weekday header.
    #[arg(long)]
    pub no_weekdays: bool,
    /// Show days from adjacent months.
    #[arg(long)]
    pub show_surrounding: bool,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct CanvasArgs {
    /// Declarative shape JSON objects. Repeat for multiple shapes.
    #[arg(long = "shape-json", visible_alias = "shape", action = clap::ArgAction::Append, value_name = "JSON")]
    pub shapes: Vec<String>,
    /// Canvas marker resolution.
    #[arg(
        long,
        default_value = "braille",
        value_parser = ["dot", "block", "bar", "braille", "half-block", "quadrant", "sextant", "octant"]
    )]
    pub marker: String,
    /// Background color or semantic token for the whole canvas.
    #[arg(long)]
    pub background_color: Option<String>,
    /// Default resolution for map shapes.
    #[arg(long, default_value = "high", value_parser = ["low", "high"])]
    pub map_resolution: String,
    /// X bounds as MIN,MAX.
    #[arg(long, default_value = "0,100")]
    pub x_bounds: String,
    /// Y bounds as MIN,MAX.
    #[arg(long, default_value = "0,100")]
    pub y_bounds: String,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct ScrollbarArgs {
    /// Orientation: vertical-right, vertical-left, horizontal, horizontal-top.
    #[arg(long, default_value = "vertical-right", value_parser = ["vertical-right", "vertical-left", "horizontal", "horizontal-top"])]
    pub orientation: String,
    /// Total scrollable units.
    #[arg(long, default_value_t = 20)]
    pub total: usize,
    /// Visible logical units; controls proportional thumb length.
    #[arg(long)]
    pub viewport_length: Option<usize>,
    /// Current scroll offset.
    #[arg(long, default_value_t = 0)]
    pub position: usize,
    /// Native symbol set. Auto follows orientation.
    #[arg(long, default_value = "auto", value_parser = ["auto", "single", "double"])]
    pub symbol_set: String,
    /// Custom thumb symbol.
    #[arg(long)]
    pub thumb_symbol: Option<String>,
    /// Custom track symbol; pass 'none' to hide the track.
    #[arg(long)]
    pub track_symbol: Option<String>,
    /// Custom begin symbol; pass 'none' to hide it.
    #[arg(long)]
    pub begin_symbol: Option<String>,
    /// Custom end symbol; pass 'none' to hide it.
    #[arg(long)]
    pub end_symbol: Option<String>,
    /// Thumb foreground color or semantic token.
    #[arg(long)]
    pub thumb_color: Option<String>,
    /// Track foreground color or semantic token.
    #[arg(long)]
    pub track_color: Option<String>,
    /// Begin symbol foreground color or semantic token.
    #[arg(long)]
    pub begin_color: Option<String>,
    /// End symbol foreground color or semantic token.
    #[arg(long)]
    pub end_color: Option<String>,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct FillArgs {
    /// Repeated character or string filling the area.
    #[arg(value_name = "SYMBOL", default_value = "·")]
    pub symbol: String,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct ClearArgs {
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct SimpleStatusArgs {
    /// Primary label or text.
    #[arg(value_name = "TEXT", default_value = "")]
    pub text: String,
    /// Secondary message or state kind.
    #[arg(long)]
    pub state: Option<String>,
    /// Optional title (for alert/dialog).
    #[arg(long)]
    pub title: Option<String>,
    /// Animation frame index (for spinner).
    #[arg(long, default_value_t = 0)]
    pub frame: usize,
    /// Checked state (for checkbox).
    #[arg(long)]
    pub checked: bool,
    /// Radio options.
    #[arg(long = "option", action = clap::ArgAction::Append)]
    pub options: Vec<String>,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct StatusbarArgs {
    #[arg(long, default_value = "")]
    pub left: String,
    #[arg(long, default_value = "")]
    pub center: String,
    #[arg(long, default_value = "")]
    pub right: String,
    #[command(flatten)]
    pub style: CommonStyleArgs,
    #[command(flatten)]
    pub layout: CommonLayoutArgs,
    #[command(flatten)]
    pub mode: CommonModeArgs,
}

#[derive(Debug, Clone, Args)]
pub struct RenderFileArgs {
    /// JSON/YAML application or component file, or '-' for stdin.
    #[arg(value_name = "FILE", default_value = "-")]
    pub file: PathBuf,
    /// Explicit render width in columns.
    #[arg(long)]
    pub width: Option<u16>,
    /// Explicit render height in rows.
    #[arg(long)]
    pub height: Option<u16>,
    /// Render statically to stdout instead of opening a terminal.
    #[arg(long = "static")]
    pub static_render: bool,
    /// Include ANSI escape sequences in static output.
    #[arg(long)]
    pub ansi: bool,
    /// Emit compact single-line JSON of the root component instead of rendering.
    #[arg(long, conflicts_with = "emit_document")]
    pub emit: bool,
    /// Emit the entire normalized application, preserving state and event metadata.
    #[arg(long, conflicts_with_all = ["emit", "static_render"])]
    pub emit_document: bool,
    /// Viewport mode: inline, fixed:N, fullscreen, or auto.
    #[arg(long, default_value = "auto")]
    pub viewport: String,
}

fn invalid(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg.into())
}

fn apply_common(
    spec: &mut ComponentSpec,
    style: &CommonStyleArgs,
    layout: &CommonLayoutArgs,
) -> io::Result<()> {
    if let Some(id) = &style.id {
        spec.id = Some(id.clone());
    }
    if let Some(key) = &style.key {
        spec.key = Some(key.clone());
    }
    let mut s = StyleProps {
        fg: style.fg.clone(),
        bg: style.bg.clone(),
        bold: style.bold.then_some(true),
        italic: style.italic.then_some(true),
        dim: style.dim.then_some(true),
        underline: style.underline.then_some(true),
        reverse: style.reverse.then_some(true),
        border: style
            .border
            .as_deref()
            .map(str::parse::<BorderStyleKind>)
            .transpose()
            .map_err(invalid)?,
        borders: style.borders.as_deref().map(|raw| {
            if raw.contains(',') {
                BorderSides::List(raw.split(',').map(|p| p.trim().to_owned()).collect())
            } else {
                BorderSides::Preset(raw.to_owned())
            }
        }),
        border_color: style.border_color.clone(),
        border_title: style.border_title.clone(),
        title_align: style
            .title_align
            .as_deref()
            .map(str::parse::<AlignKind>)
            .transpose()
            .map_err(invalid)?,
        padding: style
            .padding
            .as_deref()
            .map(SpacingSpec::parse_cli)
            .transpose()
            .map_err(invalid)?,
        margin: style
            .margin
            .as_deref()
            .map(SpacingSpec::parse_cli)
            .transpose()
            .map_err(invalid)?,
        align: style
            .align
            .as_deref()
            .map(str::parse::<AlignKind>)
            .transpose()
            .map_err(invalid)?,
        theme: style
            .theme
            .as_deref()
            .map(str::parse::<ThemeName>)
            .transpose()
            .map_err(invalid)?,
        variant: style
            .variant
            .as_deref()
            .map(str::parse::<StyleVariant>)
            .transpose()
            .map_err(invalid)?,
        class: style.class.clone(),
        ..Default::default()
    };
    std::mem::swap(&mut spec.style, &mut s);
    spec.style = s.merge(&spec.style);

    if let Some(value) = &layout.aspect_ratio {
        spec.layout.aspect_ratio = Some(value.clone());
    }
    if let Some(value) = layout.flex_grow {
        spec.layout.flex_grow = Some(value);
    }
    if let Some(value) = layout.flex_shrink {
        spec.layout.flex_shrink = Some(value);
    }
    if let Some(value) = &layout.flex_basis {
        spec.layout.flex_basis = Some(SizeConstraint::parse_str(value).map_err(invalid)?);
    }
    if let Some(value) = &layout.align_self {
        spec.layout.align_self = Some(
            serde_json::from_value(Value::String(value.clone()))
                .map_err(|err| invalid(err.to_string()))?,
        );
    }
    if let Some(w) = &layout.width {
        spec.layout.width = Some(SizeConstraint::parse_str(w).map_err(invalid)?);
    }
    if let Some(h) = &layout.height {
        spec.layout.height = Some(SizeConstraint::parse_str(h).map_err(invalid)?);
    }
    spec.layout.min_width = layout.min_width;
    spec.layout.min_height = layout.min_height;
    spec.layout.max_width = layout.max_width;
    spec.layout.max_height = layout.max_height;
    if let Some(ov) = &layout.overflow {
        spec.layout.overflow = Some(match ov.trim().to_ascii_lowercase().as_str() {
            "clip" => OverflowMode::Clip,
            "wrap" => OverflowMode::Wrap,
            "scroll" => OverflowMode::Scroll,
            "ellipsis" => OverflowMode::Ellipsis,
            _ => return Err(invalid(format!("unknown overflow mode {ov:?}"))),
        });
    }
    if let Some(vis) = &layout.visible {
        spec.layout.visible = match vis.trim() {
            "true" => Some(VisibilitySpec::Literal(true)),
            "false" => Some(VisibilitySpec::Literal(false)),
            other => Some(VisibilitySpec::Expression(other.to_owned())),
        };
    }
    Ok(())
}

fn finish_component(
    mut spec: ComponentSpec,
    mode: &CommonModeArgs,
    explicit_width: Option<u16>,
    explicit_height: Option<u16>,
) -> io::Result<i32> {
    spec.normalize();
    spec.validate().map_err(invalid)?;

    if mode.emit {
        let mut line = spec.to_ndjson_line().map_err(invalid)?;
        line.push('\n');
        write_stdout(line.as_bytes())?;
        return Ok(0);
    }

    let viewport = ViewportMode::parse(&mode.viewport).map_err(invalid)?;
    let doc = AppDocument::from_component(spec);

    if mode.static_render {
        let term_w = explicit_width
            .or_else(|| fixed_dim(&doc.root.layout.width))
            .unwrap_or_else(|| crossterm::terminal::size().map(|(w, _)| w).unwrap_or(80));
        let term_h = explicit_height
            .or_else(|| fixed_dim(&doc.root.layout.height))
            .unwrap_or_else(|| layout_engine::intrinsic_height(&doc.root, term_w));
        let rendered = layout_engine::render_static(
            &doc,
            term_w,
            term_h,
            mode.ansi,
            if mode.ansi {
                ColorSupport::detect()
            } else {
                ColorSupport::NoColor
            },
        )?;
        write_stdout(format!("{rendered}\n").as_bytes())?;
        return Ok(0);
    }

    layout_engine::run_interactive(&doc, viewport)
}

fn fixed_dim(constraint: &Option<SizeConstraint>) -> Option<u16> {
    match constraint {
        Some(SizeConstraint::Fixed(n)) => Some(*n),
        _ => None,
    }
}

pub fn run_text(args: &TextArgs) -> io::Result<i32> {
    let mut spec = ComponentSpec::new("text");
    spec.props
        .insert("content".into(), Value::String(args.content.clone()));
    if !args.line_json.is_empty() {
        let lines = args
            .line_json
            .iter()
            .map(|raw| parse_json_object(raw, "--line-json"))
            .collect::<io::Result<Vec<_>>>()?;
        spec.props.insert("lines".into(), Value::Array(lines));
    }
    if args.wrap {
        spec.props.insert("wrap".into(), Value::Bool(true));
    }
    if args.wrap_trim {
        spec.props.insert("wrap_trim".into(), Value::Bool(true));
    }
    if args.scroll_y > 0 {
        spec.props
            .insert("scroll_y".into(), Value::from(args.scroll_y));
    }
    if args.scroll_x > 0 {
        spec.props
            .insert("scroll_x".into(), Value::from(args.scroll_x));
    }
    if let Some(bind) = &args.bind {
        spec.state.bind = Some(bind.clone());
    }
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}

pub fn run_container(kind: &str, args: &ContainerArgs) -> io::Result<i32> {
    let mut spec = if let Some(path) = &args.file {
        let bytes = composition::read_bounded(Some(path.as_path()))?;
        let doc = composition::decode_app_document(&bytes, Some(path.as_path()))?;
        doc.root
    } else {
        let mut container = ComponentSpec::new(kind);
        container.children = composition::read_stdin_children(args.mode.no_stdin)?;
        container
    };
    // Deserialize through the shared IR so CLI and documents use identical names.
    if let Some(value) = &args.flex_wrap {
        spec.layout.flex_wrap = Some(
            serde_json::from_value(Value::String(value.clone()))
                .map_err(|err| invalid(err.to_string()))?,
        );
    }
    if let Some(value) = &args.align_content {
        spec.layout.align_content = Some(
            serde_json::from_value(Value::String(value.clone()))
                .map_err(|err| invalid(err.to_string()))?,
        );
    }
    if let Some(value) = &args.align_items {
        spec.layout.align_items = Some(
            serde_json::from_value(Value::String(value.clone()))
                .map_err(|err| invalid(err.to_string()))?,
        );
    }
    if let Some(gap) = args.row_gap {
        spec.layout.row_gap = Some(gap);
    }
    if let Some(gap) = args.column_gap {
        spec.layout.column_gap = Some(gap);
    }
    if let Some(justify) = &args.justify {
        spec.layout.justify = Some(
            serde_json::from_value::<JustifyKind>(Value::String(justify.clone()))
                .map_err(|err| invalid(err.to_string()))?,
        );
    }
    if let Some(gap) = args.gap {
        spec.layout.gap = Some(gap);
    }
    if let Some(title) = &args.title {
        spec.style.border_title = Some(title.clone());
        spec.props.insert(
            "title_position".into(),
            Value::String(args.title_position.clone()),
        );
    }
    if !args.title_json.is_empty() {
        let titles = args
            .title_json
            .iter()
            .map(|raw| parse_json_object(raw, "--title-json"))
            .collect::<io::Result<Vec<_>>>()?;
        spec.props.insert("titles".into(), Value::Array(titles));
    }
    if let Some(value) = &args.title_fg {
        spec.props
            .insert("title_fg".into(), Value::String(value.clone()));
    }
    if let Some(value) = &args.title_bg {
        spec.props
            .insert("title_bg".into(), Value::String(value.clone()));
    }
    if let Some(dir) = &args.direction {
        spec.layout.direction = Some(dir.parse::<LayoutDirection>().map_err(invalid)?);
    }
    if let Some(cols) = args.columns {
        spec.layout.columns = Some(cols);
    }
    if let Some(width) = args.min_column_width {
        spec.layout.min_column_width = Some(width);
    }
    if let Some(rows) = &args.auto_rows {
        spec.layout.auto_rows = Some(SizeConstraint::parse_str(rows).map_err(invalid)?);
    }
    if !args.template_columns.is_empty() {
        spec.layout.template_columns = args
            .template_columns
            .iter()
            .map(|c| SizeConstraint::parse_str(c))
            .collect::<Result<Vec<_>, _>>()
            .map_err(invalid)?;
    }
    if !args.sizes.is_empty() {
        spec.layout.sizes = args
            .sizes
            .iter()
            .map(|c| SizeConstraint::parse_str(c))
            .collect::<Result<Vec<_>, _>>()
            .map_err(invalid)?;
    }
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}

pub fn run_spacer(args: &SpacerArgs) -> io::Result<i32> {
    let mut spec = ComponentSpec::new("spacer");
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}

pub fn run_separator(args: &SeparatorArgs) -> io::Result<i32> {
    let mut spec = ComponentSpec::new("separator");
    if let Some(dir) = &args.direction {
        spec.layout.direction = Some(dir.parse::<LayoutDirection>().map_err(invalid)?);
    }
    if let Some(sym) = &args.symbol {
        spec.props
            .insert("symbol".into(), Value::String(sym.clone()));
    }
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}

pub fn run_gauge(kind: &str, args: &GaugeArgs) -> io::Result<i32> {
    let is_line = kind == "line_gauge" || kind == "line-gauge";
    let mut spec = ComponentSpec::new(kind);

    if let Some(ratio) = args.ratio {
        if !(0.0..=1.0).contains(&ratio) {
            return Err(invalid("--ratio must be between 0 and 1"));
        }
        spec.props.insert("ratio".into(), json!(ratio));
    }

    if args.use_unicode {
        if is_line {
            return Err(invalid(
                "--use-unicode is supported by gauge, not line-gauge",
            ));
        }
        spec.props.insert("use_unicode".into(), Value::Bool(true));
    }

    if args.ratio.is_none() {
        spec.props
            .insert("value".into(), Value::Number(args.value.into()));
    }

    for (key, value) in [
        ("filled_color", &args.filled_color),
        ("filled_bg", &args.filled_bg),
    ] {
        if let Some(value) = value {
            spec.props.insert(key.into(), Value::String(value.clone()));
        }
    }

    if let Some(raw) = &args.filled_style_json {
        spec.props.insert(
            "filled_style".into(),
            parse_json_object(raw, "--filled-style-json")?,
        );
    }

    if is_line {
        for (key, value) in [
            ("unfilled_color", &args.unfilled_color),
            ("unfilled_bg", &args.unfilled_bg),
            ("filled_symbol", &args.filled_symbol),
            ("unfilled_symbol", &args.unfilled_symbol),
        ] {
            if let Some(value) = value {
                spec.props.insert(key.into(), Value::String(value.clone()));
            }
        }
        if let Some(raw) = &args.unfilled_style_json {
            spec.props.insert(
                "unfilled_style".into(),
                parse_json_object(raw, "--unfilled-style-json")?,
            );
        }
    } else if args.unfilled_color.is_some()
        || args.unfilled_bg.is_some()
        || args.unfilled_style_json.is_some()
        || args.filled_symbol.is_some()
        || args.unfilled_symbol.is_some()
    {
        return Err(invalid(
            "--unfilled-color/--unfilled-bg/--unfilled-style-json and symbol flags are line-gauge-only",
        ));
    }

    if let Some(label) = &args.label {
        spec.props
            .insert("label".into(), Value::String(label.clone()));
    }
    if let Some(raw) = &args.label_json {
        spec.props
            .insert("label_rich".into(), parse_json_object(raw, "--label-json")?);
    }
    if let Some(bind) = &args.bind {
        spec.state.bind = Some(bind.clone());
    }
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}

pub fn run_list(args: &ListWidgetArgs) -> io::Result<i32> {
    let mut spec = ComponentSpec::new("list");
    let mut items: Vec<Value> = args.items.iter().cloned().map(Value::String).collect();
    for raw in &args.item_json {
        items.push(parse_json_object(raw, "--item-json")?);
    }
    spec.props.insert("items".into(), Value::Array(items));
    if args.multi {
        spec.props.insert("multi".into(), Value::Bool(true));
    }
    if let Some(selected) = args.selected {
        spec.props.insert("selected".into(), Value::from(selected));
    }
    if let Some(empty) = &args.empty_text {
        spec.props
            .insert("empty_text".into(), Value::String(empty.clone()));
    }
    spec.props
        .insert("direction".into(), Value::String(args.direction.clone()));
    spec.props.insert(
        "highlight_symbol".into(),
        Value::String(args.highlight_symbol.clone()),
    );
    spec.props.insert(
        "highlight_spacing".into(),
        Value::String(args.highlight_spacing.clone()),
    );
    spec.props.insert(
        "repeat_highlight_symbol".into(),
        Value::Bool(args.repeat_highlight_symbol),
    );
    spec.props
        .insert("scroll_padding".into(), Value::from(args.scroll_padding));
    for (key, value) in [
        ("highlight_fg", &args.highlight_fg),
        ("highlight_bg", &args.highlight_bg),
    ] {
        if let Some(value) = value {
            spec.props.insert(key.into(), Value::String(value.clone()));
        }
    }
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}

pub fn run_tabs(args: &TabsArgs) -> io::Result<i32> {
    let mut spec = ComponentSpec::new("tabs");

    for (key, value) in [
        ("highlight_fg", &args.highlight_fg),
        ("highlight_bg", &args.highlight_bg),
        ("divider", &args.divider),
        ("padding_left", &args.padding_left),
        ("padding_right", &args.padding_right),
    ] {
        if let Some(value) = value {
            spec.props.insert(key.into(), Value::String(value.clone()));
        }
    }

    for (key, raw, flag) in [
        (
            "highlight_style",
            &args.highlight_style_json,
            "--highlight-style-json",
        ),
        ("divider_rich", &args.divider_json, "--divider-json"),
        (
            "padding_left_rich",
            &args.padding_left_json,
            "--padding-left-json",
        ),
        (
            "padding_right_rich",
            &args.padding_right_json,
            "--padding-right-json",
        ),
    ] {
        if let Some(raw) = raw {
            spec.props.insert(key.into(), parse_json_object(raw, flag)?);
        }
    }

    let mut titles = args
        .titles
        .iter()
        .cloned()
        .map(Value::String)
        .collect::<Vec<_>>();
    for raw in &args.title_json {
        titles.push(parse_json_object(raw, "--title-json")?);
    }
    spec.props.insert("titles".into(), Value::Array(titles));

    if args.no_selection {
        spec.props.insert("selected".into(), Value::Null);
    } else {
        spec.props
            .insert("selected".into(), Value::from(args.selected));
    }

    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}

pub fn run_sparkline(args: &SparklineArgs) -> io::Result<i32> {
    let mut spec = ComponentSpec::new("sparkline");
    // Preserve native Sparkline options in the shared component document.
    for (key, value) in [
        ("direction", &args.direction),
        ("bar_set", &args.bar_set),
        ("absent_symbol", &args.absent_symbol),
        ("absent_color", &args.absent_color),
    ] {
        if let Some(value) = value {
            spec.props.insert(key.into(), Value::String(value.clone()));
        }
    }

    // Ratatui treats None as an absent sample, which is distinct from numeric zero.
    let data = if args.samples.is_empty() {
        args.data.iter().copied().map(Value::from).collect()
    } else {
        args.samples
            .iter()
            .map(|sample| {
                let normalized = sample.trim().to_ascii_lowercase();
                if matches!(normalized.as_str(), "null" | "none") {
                    return Ok(Value::Null);
                }
                sample.parse::<u64>().map(Value::from).map_err(|_| {
                    invalid(format!(
                        "invalid --sample {sample:?}; expected an unsigned integer or null"
                    ))
                })
            })
            .collect::<io::Result<Vec<_>>>()?
    };
    spec.props.insert("data".into(), Value::Array(data));
    if let Some(max) = args.max {
        spec.props.insert("max".into(), Value::from(max));
    }
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}

fn parse_bar_token(entry: &str) -> io::Result<Value> {
    let (label, val_str) = entry
        .split_once(':')
        .ok_or_else(|| invalid(format!("bar expects LABEL:VALUE, got {entry:?}")))?;
    let value = val_str
        .trim()
        .parse::<u64>()
        .map_err(|_| invalid(format!("invalid bar value in {entry:?}")))?;
    Ok(json!({ "label": label.trim(), "value": value }))
}

fn parse_json_object(raw: &str, flag: &str) -> io::Result<Value> {
    let value: Value = serde_json::from_str(raw)
        .map_err(|error| invalid(format!("invalid {flag} JSON: {error}")))?;
    if !value.is_object() {
        return Err(invalid(format!("{flag} expects a JSON object")));
    }
    Ok(value)
}

pub fn run_bar_chart(args: &BarChartArgs) -> io::Result<i32> {
    let mut bars = args
        .bars
        .iter()
        .map(|entry| parse_bar_token(entry))
        .collect::<io::Result<Vec<_>>>()?;
    for raw in &args.bar_json {
        bars.push(parse_json_object(raw, "--bar-json")?);
    }

    let mut groups = Vec::new();
    for raw in &args.groups {
        let (label, values) = raw
            .split_once('=')
            .ok_or_else(|| invalid(format!("--group expects LABEL=A:1,B:2, got {raw:?}")))?;
        let group_bars = values
            .split(',')
            .filter(|entry| !entry.trim().is_empty())
            .map(|entry| parse_bar_token(entry.trim()))
            .collect::<io::Result<Vec<_>>>()?;
        if group_bars.is_empty() {
            return Err(invalid(format!(
                "--group {label:?} must contain at least one bar"
            )));
        }
        groups.push(json!({ "label": label.trim(), "bars": group_bars }));
    }
    for raw in &args.group_json {
        groups.push(parse_json_object(raw, "--group-json")?);
    }

    let mut spec = ComponentSpec::new("bar_chart");
    if !bars.is_empty() {
        spec.props.insert("bars".into(), Value::Array(bars));
    }
    if !groups.is_empty() {
        spec.props.insert("groups".into(), Value::Array(groups));
    }
    spec.props
        .insert("bar_width".into(), Value::from(args.bar_width));
    spec.props
        .insert("bar_gap".into(), Value::from(args.bar_gap));
    spec.props
        .insert("direction".into(), Value::String(args.direction.clone()));
    if let Some(group_gap) = args.group_gap {
        spec.props
            .insert("group_gap".into(), Value::from(group_gap));
    }
    for (key, value) in [
        ("bar_set", &args.bar_set),
        ("bar_color", &args.bar_color),
        ("value_color", &args.value_color),
        ("label_color", &args.label_color),
    ] {
        if let Some(value) = value {
            spec.props.insert(key.into(), Value::String(value.clone()));
        }
    }
    if let Some(max) = args.max {
        spec.props.insert("max".into(), Value::from(max));
    }
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}
fn parse_chart_point(raw: &str, separator: char, flag: &str) -> io::Result<Value> {
    let (x_raw, y_raw) = raw
        .split_once(separator)
        .ok_or_else(|| invalid(format!("{flag} expects X{separator}Y, got {raw:?}")))?;
    let x = x_raw
        .trim()
        .parse::<f64>()
        .map_err(|_| invalid(format!("invalid X coordinate in {raw:?}")))?;
    let y = y_raw
        .trim()
        .parse::<f64>()
        .map_err(|_| invalid(format!("invalid Y coordinate in {raw:?}")))?;
    Ok(json!([x, y]))
}

fn parse_chart_points_csv(raw: &str, flag: &str) -> io::Result<Vec<Value>> {
    raw.split(',')
        .filter(|point| !point.trim().is_empty())
        .map(|point| parse_chart_point(point.trim(), ':', flag))
        .collect()
}

fn parse_dataset_shorthand(raw: &str) -> io::Result<Value> {
    let (name, points) = raw
        .split_once('=')
        .ok_or_else(|| invalid(format!("--dataset expects NAME=X:Y,X:Y, got {raw:?}")))?;
    let points = parse_chart_points_csv(points, "--dataset")?;
    if points.is_empty() {
        return Err(invalid(format!(
            "--dataset {name:?} must contain at least one point"
        )));
    }
    Ok(json!({ "name": name.trim(), "kind": "line", "points": points }))
}

pub fn run_chart(args: &ChartArgs) -> io::Result<i32> {
    let mut single_points = args
        .points
        .iter()
        .map(|entry| parse_chart_point(entry, ',', "--point"))
        .collect::<io::Result<Vec<_>>>()?;
    if let Some(csv) = &args.points_csv {
        single_points.extend(parse_chart_points_csv(csv, "--points")?);
    }

    let mut datasets = Vec::new();
    if !single_points.is_empty() || (args.datasets.is_empty() && args.dataset_json.is_empty()) {
        let mut dataset = json!({
            "name": args.name,
            "kind": args.kind,
            "marker": args.marker,
            "points": single_points,
        });
        if let Some(color) = &args.dataset_color {
            dataset["color"] = Value::String(color.clone());
        }
        if let Some(fill_to_y) = args.fill_to_y {
            dataset["fill_to_y"] = json!(fill_to_y);
        }
        datasets.push(dataset);
    }
    for raw in &args.datasets {
        datasets.push(parse_dataset_shorthand(raw)?);
    }
    for raw in &args.dataset_json {
        datasets.push(parse_json_object(raw, "--dataset-json")?);
    }

    let mut spec = ComponentSpec::new("chart");
    spec.props.insert("datasets".into(), Value::Array(datasets));
    for (key, value) in [
        ("x_title", &args.x_title),
        ("y_title", &args.y_title),
        ("x_labels_align", &args.x_labels_align),
        ("y_labels_align", &args.y_labels_align),
        ("x_axis_color", &args.x_axis_color),
        ("y_axis_color", &args.y_axis_color),
        ("x_title_color", &args.x_title_color),
        ("y_title_color", &args.y_title_color),
        ("legend_position", &args.legend_position),
    ] {
        if let Some(value) = value {
            spec.props.insert(key.into(), Value::String(value.clone()));
        }
    }
    if !args.x_labels.is_empty() {
        spec.props.insert(
            "x_labels".into(),
            Value::Array(args.x_labels.iter().cloned().map(Value::String).collect()),
        );
    }
    if !args.y_labels.is_empty() {
        spec.props.insert(
            "y_labels".into(),
            Value::Array(args.y_labels.iter().cloned().map(Value::String).collect()),
        );
    }
    if let Some(xb) = &args.x_bounds {
        spec.props.insert("x_bounds".into(), parse_f64_pair(xb)?);
    }
    if let Some(yb) = &args.y_bounds {
        spec.props.insert("y_bounds".into(), parse_f64_pair(yb)?);
    }
    if let Some(raw) = &args.legend_width_constraint {
        let parsed = SizeConstraint::parse_str(raw).map_err(invalid)?;
        spec.props.insert(
            "legend_width_constraint".into(),
            Value::String(parsed.canonical_string()),
        );
    }
    if let Some(raw) = &args.legend_height_constraint {
        let parsed = SizeConstraint::parse_str(raw).map_err(invalid)?;
        spec.props.insert(
            "legend_height_constraint".into(),
            Value::String(parsed.canonical_string()),
        );
    }
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}
fn parse_f64_pair(raw: &str) -> io::Result<Value> {
    let (a, b) = raw
        .split_once(',')
        .ok_or_else(|| invalid(format!("expected MIN,MAX bounds, got {raw:?}")))?;
    let min = a
        .trim()
        .parse::<f64>()
        .map_err(|_| invalid(format!("invalid bound {a:?}")))?;
    let max = b
        .trim()
        .parse::<f64>()
        .map_err(|_| invalid(format!("invalid bound {b:?}")))?;
    Ok(json!([min, max]))
}

pub fn run_calendar(args: &CalendarArgs) -> io::Result<i32> {
    let month = time::Month::try_from(args.month)
        .map_err(|_| invalid("--month must be between 1 and 12"))?;
    time::Date::from_calendar_date(args.year, month, args.day)
        .map_err(|error| invalid(format!("invalid calendar date: {error}")))?;

    let mut events = Vec::new();
    for raw in &args.event_json {
        events.push(parse_json_object(raw, "--event-json")?);
    }

    let mut spec = ComponentSpec::new("calendar");
    spec.props.insert("year".into(), Value::from(args.year));
    spec.props.insert("month".into(), Value::from(args.month));
    spec.props.insert("day".into(), Value::from(args.day));
    spec.props
        .insert("show_month".into(), Value::Bool(!args.no_month));
    spec.props
        .insert("show_weekdays".into(), Value::Bool(!args.no_weekdays));
    spec.props.insert(
        "show_surrounding".into(),
        Value::Bool(args.show_surrounding),
    );
    spec.props
        .insert("show_today".into(), Value::Bool(!args.no_today));
    if !args.highlights.is_empty() {
        spec.props.insert(
            "highlights".into(),
            Value::Array(args.highlights.iter().copied().map(Value::from).collect()),
        );
    }
    if !events.is_empty() {
        spec.props.insert("events".into(), Value::Array(events));
    }
    for (key, value) in [
        ("today_color", &args.today_color),
        ("today_bg", &args.today_bg),
        ("highlight_color", &args.highlight_color),
        ("highlight_bg", &args.highlight_bg),
        ("month_color", &args.month_color),
        ("weekdays_color", &args.weekdays_color),
        ("surrounding_color", &args.surrounding_color),
    ] {
        if let Some(value) = value {
            spec.props.insert(key.into(), Value::String(value.clone()));
        }
    }
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}

pub fn run_canvas(args: &CanvasArgs) -> io::Result<i32> {
    let mut shapes = Vec::new();
    for raw in &args.shapes {
        shapes.push(parse_json_object(raw, "--shape-json")?);
    }
    let mut spec = ComponentSpec::new("canvas");
    spec.props.insert("shapes".into(), Value::Array(shapes));
    spec.props
        .insert("marker".into(), Value::String(args.marker.clone()));
    spec.props.insert(
        "map_resolution".into(),
        Value::String(args.map_resolution.clone()),
    );
    if let Some(color) = &args.background_color {
        spec.props
            .insert("background_color".into(), Value::String(color.clone()));
    }
    spec.props
        .insert("x_bounds".into(), parse_f64_pair(&args.x_bounds)?);
    spec.props
        .insert("y_bounds".into(), parse_f64_pair(&args.y_bounds)?);
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}
pub fn run_scrollbar(args: &ScrollbarArgs) -> io::Result<i32> {
    if args.total == 0 {
        return Err(invalid("--total must be greater than zero"));
    }
    if matches!(args.viewport_length, Some(0)) {
        return Err(invalid("--viewport-length must be greater than zero"));
    }
    if args.position >= args.total {
        return Err(invalid(format!(
            "--position {} is outside content length {}; expected 0..{}",
            args.position,
            args.total,
            args.total.saturating_sub(1)
        )));
    }

    let mut spec = ComponentSpec::new("scrollbar");
    spec.props.insert(
        "orientation".into(),
        Value::String(args.orientation.clone()),
    );
    spec.props.insert("total".into(), Value::from(args.total));
    spec.props
        .insert("position".into(), Value::from(args.position));
    spec.props
        .insert("symbol_set".into(), Value::String(args.symbol_set.clone()));
    if let Some(viewport) = args.viewport_length {
        spec.props
            .insert("viewport_length".into(), Value::from(viewport));
    }
    for (key, value) in [
        ("thumb_symbol", &args.thumb_symbol),
        ("track_symbol", &args.track_symbol),
        ("begin_symbol", &args.begin_symbol),
        ("end_symbol", &args.end_symbol),
        ("thumb_color", &args.thumb_color),
        ("track_color", &args.track_color),
        ("begin_color", &args.begin_color),
        ("end_color", &args.end_color),
    ] {
        if let Some(value) = value {
            spec.props.insert(key.into(), Value::String(value.clone()));
        }
    }
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}

pub fn run_fill(args: &FillArgs) -> io::Result<i32> {
    let mut spec = ComponentSpec::new("fill");
    spec.props
        .insert("symbol".into(), Value::String(args.symbol.clone()));
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}

pub fn run_clear(args: &ClearArgs) -> io::Result<i32> {
    let mut spec = ComponentSpec::new("clear");
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}

pub fn run_simple_widget(kind: &str, args: &SimpleStatusArgs) -> io::Result<i32> {
    let mut spec = ComponentSpec::new(kind);
    match kind {
        "alert" => {
            if let Some(title) = &args.title {
                spec.props
                    .insert("title".into(), Value::String(title.clone()));
            }
            spec.props
                .insert("message".into(), Value::String(args.text.clone()));
        }
        "badge" => {
            spec.props
                .insert("text".into(), Value::String(args.text.clone()));
        }
        "status" => {
            spec.props
                .insert("label".into(), Value::String(args.text.clone()));
            spec.props.insert(
                "state".into(),
                Value::String(args.state.clone().unwrap_or_else(|| "info".into())),
            );
        }
        "spinner" => {
            spec.props
                .insert("label".into(), Value::String(args.text.clone()));
            spec.props.insert("frame".into(), Value::from(args.frame));
        }
        "checkbox" => {
            spec.props
                .insert("label".into(), Value::String(args.text.clone()));
            spec.props
                .insert("checked".into(), Value::Bool(args.checked));
        }
        "radio" => {
            spec.props.insert(
                "options".into(),
                Value::Array(args.options.iter().cloned().map(Value::String).collect()),
            );
        }
        "button" => {
            spec.props
                .insert("label".into(), Value::String(args.text.clone()));
        }
        "dialog" => {
            if let Some(title) = &args.title {
                spec.props
                    .insert("title".into(), Value::String(title.clone()));
            }
            spec.props
                .insert("message".into(), Value::String(args.text.clone()));
        }
        _ => {
            spec.props
                .insert("text".into(), Value::String(args.text.clone()));
        }
    }
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}

pub fn run_statusbar(args: &StatusbarArgs) -> io::Result<i32> {
    let mut spec = ComponentSpec::new("statusbar");
    spec.props
        .insert("left".into(), Value::String(args.left.clone()));
    spec.props
        .insert("center".into(), Value::String(args.center.clone()));
    spec.props
        .insert("right".into(), Value::String(args.right.clone()));
    apply_common(&mut spec, &args.style, &args.layout)?;
    finish_component(spec, &args.mode, None, None)
}

pub fn run_render_file(args: &RenderFileArgs) -> io::Result<i32> {
    let path = if args.file.as_os_str() == "-" {
        None
    } else {
        Some(args.file.as_path())
    };
    let bytes = composition::read_bounded(path)?;
    let doc = composition::decode_app_document(&bytes, path)?;
    // A component stream and an application envelope have different contracts.
    // Borrow the document for serialization so no state or event metadata is lost.
    if args.emit_document {
        let line = serde_json::to_string(&doc).map_err(io::Error::other)?;
        write_stdout(format!("{line}\n").as_bytes())?;
        return Ok(0);
    }
    if args.emit {
        let mut line = doc.root.to_ndjson_line().map_err(invalid)?;
        line.push('\n');
        write_stdout(line.as_bytes())?;
        return Ok(0);
    }
    if args.static_render {
        let width = args
            .width
            .unwrap_or_else(|| crossterm::terminal::size().map(|(w, _)| w).unwrap_or(80));
        let height = args
            .height
            .unwrap_or_else(|| layout_engine::intrinsic_height(&doc.root, width));
        let rendered = layout_engine::render_static(
            &doc,
            width,
            height,
            args.ansi,
            if args.ansi {
                ColorSupport::detect()
            } else {
                ColorSupport::NoColor
            },
        )?;
        write_stdout(format!("{rendered}\n").as_bytes())?;
        return Ok(0);
    }
    let viewport = ViewportMode::parse(&args.viewport).map_err(invalid)?;
    layout_engine::run_interactive(&doc, viewport)
}
