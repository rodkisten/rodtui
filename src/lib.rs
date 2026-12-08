//! RodTUI public library and CLI runtime.
//!
//! Exposes the unified declarative intermediate representation ([`ir`]),
//! shared styling and semantic themes ([`style`]), CLI command definitions
//! ([`Cli`], [`Commands`]), and the existing interactive components.

pub mod catalog;
pub mod choice;
pub mod choose;
pub mod composition;
pub mod config;
pub mod config_cli;
pub mod data;
pub mod diagnostic;
pub mod flow;
pub mod form;
pub mod input;
pub mod ir;
pub mod lang;
pub mod layout;
pub mod layout_engine;
pub mod menu;
pub mod motion;
pub mod output;
pub mod registry;
pub mod runtime;
pub mod style;
pub mod table;
pub mod terminal_backend;
pub mod terminal_session;
pub mod widgets_cli;

use catalog::{RegistryArgs, RunArgs, SchemaArgs};
use clap::{Parser, Subcommand};
use flow::FlowArgs;
use registry::{ChooseArgs, ConfirmArgs, ConfirmOutput, InputArgs, InputOutput, TableArgs};
use std::io::{self, Write};

/// Re-exported common types for Rust SDK consumers and the Kitchen Sink app.
pub mod prelude {
    pub use crate::ir::{
        ActionSpec, AppDocument, ComponentSpec, DataSourceSpec, EventBindingSpec, KeyBindingSpec,
        LayoutDirection, LayoutProps, OverflowMode, PreviewSpec, SizeConstraint, SourceFormat,
        StateProps, VisibilitySpec, IR_VERSION,
    };
    pub use crate::style::{
        AlignKind, BorderSides, BorderStyleKind, ColorSupport, ResolvedStyle, SemanticTheme,
        SemanticToken, SpacingSpec, StyleProps, StyleVariant, ThemeName,
    };
}

/// Clap turns these Rust types into validated CLI arguments and generated help.
#[derive(Debug, Parser)]
#[command(
    name = "rodtui",
    version,
    about = "🦀 Compose delightful terminal interfaces"
)]
pub struct Cli {
    /// Select which rodtui command to execute.
    #[command(subcommand)]
    pub command: Commands,
}

/// Each enum variant represents one public subcommand.
#[derive(Debug, Subcommand)]
pub enum Commands {
    /// RodLang language tooling.
    Lang(lang::LangArgs),
    /// Choose one or more values from arguments, files, or piped stdin.
    Choose(ChooseArgs),
    /// Ask a themed yes/no question with shell-friendly exit codes.
    Confirm(ConfirmArgs),
    /// Edit and validate one line of text.
    Input(InputArgs),
    /// Describe components and arguments as machine-readable JSON.
    Registry(RegistryArgs),
    /// Generate JSON Schema for declarative component documents.
    Schema(SchemaArgs),
    /// Execute choose, confirm, or input from a JSON document.
    Run(RunArgs),
    /// Execute a conditional multi-component JSON flow.
    Flow(FlowArgs),
    /// Transform structured JSON or JSONL data without opening a terminal.
    Data(data::DataArgs),
    /// Render and select structured table rows.
    Table(Box<TableArgs>),
    /// Navigate a structured hierarchical menu.
    Menu(menu::MenuArgs),
    /// Render a declarative layout.
    Layout(layout::LayoutArgs),
    /// Validate configuration without opening a terminal.
    Validate(config_cli::ValidateArgs),
    /// Check configuration using the shared validators.
    Check(config_cli::ValidateArgs),
    /// Convert between JSON and YAML.
    Convert(config_cli::ConvertArgs),
    /// Format a configuration document without modifying its source.
    Fmt(config_cli::FmtArgs),
    /// Explain a documented diagnostic code.
    Explain(config_cli::ExplainArgs),
    /// Evaluate event bindings without a terminal.
    Events(runtime::EventArgs),
    /// Render a declarative JSON or YAML component/application document.
    Render(widgets_cli::RenderFileArgs),
    /// Render or emit a paragraph/text component.
    Text(widgets_cli::TextArgs),
    /// Render or emit a bordered container block.
    Block(widgets_cli::ContainerArgs),
    /// Compose children horizontally in a row.
    Row(widgets_cli::ContainerArgs),
    /// Compose children vertically in a column.
    Column(widgets_cli::ContainerArgs),
    /// Center a child component inside the available area.
    Center(widgets_cli::ContainerArgs),
    /// Arrange children in a responsive multi-column grid.
    Grid(widgets_cli::ContainerArgs),
    /// Layer children in a z-order stack.
    Stack(widgets_cli::ContainerArgs),
    /// Split the area into sized panes.
    Split(widgets_cli::ContainerArgs),
    /// Render or emit flexible empty space.
    Spacer(widgets_cli::SpacerArgs),
    /// Render or emit a horizontal or vertical separator line.
    Separator(widgets_cli::SeparatorArgs),
    /// Render or emit a progress gauge.
    Gauge(widgets_cli::GaugeArgs),
    /// Render or emit a single-line gauge.
    LineGauge(widgets_cli::GaugeArgs),
    /// Render or emit a selectable list widget.
    List(widgets_cli::ListWidgetArgs),
    /// Render or emit a tab bar widget.
    Tabs(widgets_cli::TabsArgs),
    /// Render or emit a sparkline chart.
    Sparkline(widgets_cli::SparklineArgs),
    /// Render or emit a bar chart.
    BarChart(widgets_cli::BarChartArgs),
    /// Render or emit a multi-series cartesian chart.
    ///
    /// Chart has a deliberately rich argument surface. Boxing only this payload
    /// keeps the public command enum compact without changing parsing semantics;
    /// Clap implements `Args` and `FromArgMatches` for `Box<T>`.
    Chart(Box<widgets_cli::ChartArgs>),
    /// Render or emit a monthly calendar widget.
    Calendar(widgets_cli::CalendarArgs),
    /// Render or emit a declarative geometric canvas.
    Canvas(widgets_cli::CanvasArgs),
    /// Render or emit a standalone scrollbar.
    Scrollbar(widgets_cli::ScrollbarArgs),
    /// Render or emit a filled symbol region.
    Fill(widgets_cli::FillArgs),
    /// Render or emit a clear-area overlay primitive.
    Clear(widgets_cli::ClearArgs),
    /// Render or emit a styled alert box.
    Alert(widgets_cli::SimpleStatusArgs),
    /// Render or emit an inline badge.
    Badge(widgets_cli::SimpleStatusArgs),
    /// Render or emit a semantic status indicator.
    Status(widgets_cli::SimpleStatusArgs),
    /// Render or emit a spinner frame.
    Spinner(widgets_cli::SimpleStatusArgs),
    /// Render or emit a checkbox widget.
    Checkbox(widgets_cli::SimpleStatusArgs),
    /// Render or emit a radio group widget.
    Radio(widgets_cli::SimpleStatusArgs),
    /// Render or emit a button widget.
    Button(widgets_cli::SimpleStatusArgs),
    /// Render or emit a centered dialog overlay.
    Dialog(widgets_cli::SimpleStatusArgs),
    /// Render or emit a three-slot status bar.
    Statusbar(widgets_cli::StatusbarArgs),
}

/// Parse CLI arguments from the process environment and return the documented exit code.
pub fn run_cli() -> io::Result<i32> {
    let cli = Cli::parse();
    execute(cli.command)
}

/// Execute an already parsed command, including declarative commands resolved at runtime.
pub fn execute(command: Commands) -> io::Result<i32> {
    match command {
        Commands::Lang(args) => lang::run(&args),
        Commands::Events(args) => runtime::run(&args),
        Commands::Choose(args) => {
            let items = input::collect_items(&args)?;
            if items.is_empty() {
                return Ok(1);
            }
            let state = choice::ChoiceState::new(items, &args)
                .map_err(|message| io::Error::new(io::ErrorKind::InvalidInput, message))?;
            match choose::choose(&args, state)? {
                choose::ChooseResult::Accepted(outcome) => {
                    let stdout = io::stdout();
                    let mut writer = stdout.lock();
                    match output::write_outcome(&mut writer, &args, &outcome) {
                        Ok(()) => writer.flush()?,
                        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => return Ok(0),
                        Err(error) => return Err(error),
                    }
                    Ok(0)
                }
                choose::ChooseResult::NoMatch => Ok(1),
                choose::ChooseResult::Cancelled | choose::ChooseResult::Back => Ok(130),
            }
        }
        Commands::Confirm(args) => match form::confirm(&args)? {
            form::FormResult::Accepted(value) => {
                let rendered = match args.output {
                    ConfirmOutput::None => None,
                    ConfirmOutput::Text => Some(format!("{value}\n")),
                    ConfirmOutput::Json => {
                        Some(format!("{}\n", serde_json::json!({ "confirmed": value })))
                    }
                };
                if let Some(rendered) = rendered {
                    write_stdout(rendered.as_bytes())?;
                }
                Ok(if value { 0 } else { 1 })
            }
            form::FormResult::Cancelled => Ok(130),
        },
        Commands::Input(args) => {
            let initial = form::initial_input(&args)?;
            match form::input(&args, initial)? {
                form::FormResult::Accepted(value) => {
                    let rendered = match args.output {
                        InputOutput::Text => format!("{value}\n"),
                        InputOutput::Json => {
                            format!("{}\n", serde_json::json!({ "value": value }))
                        }
                    };
                    write_stdout(rendered.as_bytes())?;
                    Ok(0)
                }
                form::FormResult::Cancelled => Ok(130),
            }
        }
        Commands::Table(args) => {
            let rows = table::collect_rows(&args)?;
            if rows.is_empty() && args.row_json.is_empty() {
                return Ok(1);
            }
            let state = table::TableStateModel::new(rows, &args)
                .map_err(|message| io::Error::new(io::ErrorKind::InvalidInput, message))?;
            match table::table(&args, state)? {
                table::TableResult::Accepted(outcome) => {
                    let stdout = io::stdout();
                    let mut writer = stdout.lock();
                    match table::write_outcome(&mut writer, &args, &outcome) {
                        Ok(()) => writer.flush()?,
                        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => return Ok(0),
                        Err(error) => return Err(error),
                    }
                    Ok(0)
                }
                table::TableResult::NoMatch => Ok(1),
                table::TableResult::Cancelled => Ok(130),
            }
        }

        Commands::Registry(args) => {
            write_stdout(&catalog::registry_json(&args)?)?;
            Ok(0)
        }
        Commands::Schema(args) => {
            write_stdout(&catalog::schema_json(&args)?)?;
            Ok(0)
        }
        Commands::Run(args) => {
            let (command, argv) = catalog::resolve_run(&args)?;
            if args.dry_run {
                let rendered = serde_json::to_vec_pretty(&argv).map_err(io::Error::other)?;
                write_stdout(&rendered)?;
                write_stdout(b"\n")?;
                Ok(0)
            } else {
                execute(command)
            }
        }
        Commands::Validate(args) | Commands::Check(args) => {
            write_stdout(&config_cli::validate(&args)?)?;
            Ok(0)
        }
        Commands::Fmt(args) => {
            let (bytes, status) = config_cli::format_document(&args)?;
            write_stdout(&bytes)?;
            Ok(status)
        }
        Commands::Convert(args) => {
            write_stdout(&config_cli::convert(&args)?)?;
            Ok(0)
        }
        Commands::Explain(args) => {
            write_stdout(&config_cli::explain(&args)?)?;
            Ok(0)
        }
        Commands::Layout(args) => layout::run(&args),
        Commands::Menu(args) => match menu::run(&args)? {
            menu::MenuResult::Selected(value) => {
                let mut bytes = serde_json::to_vec(&value).map_err(io::Error::other)?;
                bytes.push(b'\n');
                write_stdout(&bytes)?;
                Ok(0)
            }
            menu::MenuResult::Empty => Ok(1),
            menu::MenuResult::Cancelled => Ok(130),
        },
        Commands::Data(args) => {
            write_stdout(&data::run(&args)?)?;
            Ok(0)
        }
        Commands::Flow(args) => {
            let execution = flow::run(&args)?;
            write_stdout(&flow::report_json(&execution, args.compact)?)?;
            Ok(execution.exit_code)
        }
        Commands::Render(args) => widgets_cli::run_render_file(&args),
        Commands::Text(args) => widgets_cli::run_text(&args),
        Commands::Block(args) => widgets_cli::run_container("block", &args),
        Commands::Row(args) => widgets_cli::run_container("row", &args),
        Commands::Column(args) => widgets_cli::run_container("column", &args),
        Commands::Center(args) => widgets_cli::run_container("center", &args),
        Commands::Grid(args) => widgets_cli::run_container("grid", &args),
        Commands::Stack(args) => widgets_cli::run_container("stack", &args),
        Commands::Split(args) => widgets_cli::run_container("split", &args),
        Commands::Spacer(args) => widgets_cli::run_spacer(&args),
        Commands::Separator(args) => widgets_cli::run_separator(&args),
        Commands::Gauge(args) => widgets_cli::run_gauge("gauge", &args),
        Commands::LineGauge(args) => widgets_cli::run_gauge("line_gauge", &args),
        Commands::List(args) => widgets_cli::run_list(&args),
        Commands::Tabs(args) => widgets_cli::run_tabs(&args),
        Commands::Sparkline(args) => widgets_cli::run_sparkline(&args),
        Commands::BarChart(args) => widgets_cli::run_bar_chart(&args),
        Commands::Chart(args) => widgets_cli::run_chart(&args),
        Commands::Calendar(args) => widgets_cli::run_calendar(&args),
        Commands::Canvas(args) => widgets_cli::run_canvas(&args),
        Commands::Scrollbar(args) => widgets_cli::run_scrollbar(&args),
        Commands::Fill(args) => widgets_cli::run_fill(&args),
        Commands::Clear(args) => widgets_cli::run_clear(&args),
        Commands::Alert(args) => widgets_cli::run_simple_widget("alert", &args),
        Commands::Badge(args) => widgets_cli::run_simple_widget("badge", &args),
        Commands::Status(args) => widgets_cli::run_simple_widget("status", &args),
        Commands::Spinner(args) => widgets_cli::run_simple_widget("spinner", &args),
        Commands::Checkbox(args) => widgets_cli::run_simple_widget("checkbox", &args),
        Commands::Radio(args) => widgets_cli::run_simple_widget("radio", &args),
        Commands::Button(args) => widgets_cli::run_simple_widget("button", &args),
        Commands::Dialog(args) => widgets_cli::run_simple_widget("dialog", &args),
        Commands::Statusbar(args) => widgets_cli::run_statusbar(&args),
    }
}

/// Write a machine-readable result while treating a closed pipeline as success.
pub fn write_stdout(bytes: &[u8]) -> io::Result<()> {
    let stdout = io::stdout();
    let mut writer = stdout.lock();
    match writer.write_all(bytes).and_then(|()| writer.flush()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(error),
    }
}

/// Reusable primitives for streaming log viewers.
pub mod log_view {
    use ratatui::{
        style::{Color, Style},
        text::{Line, Span},
    };
    /// Match literal text without changing UTF-8 byte boundaries.
    pub fn matches(text: &str, query: &str) -> bool {
        query.is_empty()
            || text
                .to_ascii_lowercase()
                .contains(&query.to_ascii_lowercase())
    }
    /// Preserve existing semantic styles outside matching spans.
    pub fn highlight(line: Line<'_>, query: &str) -> Line<'static> {
        let mut spans = Vec::new();
        let needle = query.to_ascii_lowercase();
        for span in line.spans {
            let text = span.content.into_owned();
            let lower = text.to_ascii_lowercase();
            let mut start = 0;
            if !needle.is_empty() {
                for (index, _) in lower.match_indices(&needle) {
                    spans.push(Span::styled(text[start..index].to_owned(), span.style));
                    spans.push(Span::styled(
                        text[index..index + needle.len()].to_owned(),
                        span.style
                            .fg(Color::Rgb(18, 18, 22))
                            .bg(Color::Rgb(250, 204, 100)),
                    ));
                    start = index + needle.len();
                }
            }
            spans.push(Span::styled(text[start..].to_owned(), span.style));
        }
        Line::from(spans).style(line.style)
    }
    /// Center an ASCII label between dotted rules, with rounded Unicode end caps.
    pub fn centered_label(width: u16, label: &str, color: Color) -> Line<'static> {
        let label: String = label
            .chars()
            .take(width.saturating_sub(4) as usize)
            .collect();
        let remaining = (width as usize).saturating_sub(label.chars().count() + 4);
        let rule = Style::default().fg(Color::DarkGray);
        let fill = Style::default().fg(Color::Rgb(18, 18, 22)).bg(color);
        Line::from(vec![
            Span::styled("┄".repeat(remaining / 2), rule),
            Span::styled("", Style::default().fg(color)),
            Span::styled(format!(" {label} "), fill),
            Span::styled("", Style::default().fg(color)),
            Span::styled("┄".repeat(remaining - remaining / 2), rule),
        ])
    }
    /// Find the active group at the wrapped viewport offset.
    pub fn sticky_header(lines: &[Line<'_>], width: u16, offset: usize) -> Option<Line<'static>> {
        use ratatui::widgets::{Paragraph, Wrap};
        let mut row = 0usize;
        let mut header = None;
        for line in lines {
            if row > offset {
                break;
            }
            if line.spans.iter().any(|span| span.content.contains("")) {
                header = Some(
                    Line::from(
                        line.spans
                            .iter()
                            .map(|span| Span::styled(span.content.to_string(), span.style))
                            .collect::<Vec<_>>(),
                    )
                    .style(line.style),
                );
            }
            row += Paragraph::new(line.clone())
                .wrap(Wrap { trim: false })
                .line_count(width.max(1));
        }
        header
    }
    /// Decode SGR colors, including legacy streams that lost their ESC byte.
    pub fn ansi_line(text: &str, base: Style) -> Line<'static> {
        let mut spans = Vec::new();
        let mut style = base;
        let mut rest = text;
        while let Some(i) = rest.find('[') {
            let tail = &rest[i + 1..];
            let n = tail
                .bytes()
                .take_while(|b| b.is_ascii_digit() || *b == b';')
                .count();
            if tail.as_bytes().get(n) != Some(&b'm') {
                let end = i + 1;
                spans.push(Span::styled(rest[..end].to_owned(), style));
                rest = &rest[end..];
                continue;
            }
            let prefix = rest[..i].trim_end_matches('\u{1b}');
            spans.push(Span::styled(prefix.to_owned(), style));
            let codes: Vec<u8> = tail[..n]
                .split(';')
                .map(|v| v.parse().unwrap_or(0))
                .collect();
            let mut j = 0;
            while j < codes.len() {
                match codes[j] {
                    0 => style = base,
                    1 => style = style.add_modifier(ratatui::style::Modifier::BOLD),
                    22 => style = style.remove_modifier(ratatui::style::Modifier::BOLD),
                    30..=37 => style = style.fg(Color::Indexed(codes[j] - 30)),
                    90..=97 => style = style.fg(Color::Indexed(codes[j] - 90 + 8)),
                    39 => style = style.fg(base.fg.unwrap_or(Color::Reset)),
                    38 | 48 if codes.get(j + 1) == Some(&5) && j + 2 < codes.len() => {
                        let color = Color::Indexed(codes[j + 2]);
                        style = if codes[j] == 38 {
                            style.fg(color)
                        } else {
                            style.bg(color)
                        };
                        j += 2;
                    }
                    38 | 48 if codes.get(j + 1) == Some(&2) && j + 4 < codes.len() => {
                        let color = Color::Rgb(codes[j + 2], codes[j + 3], codes[j + 4]);
                        style = if codes[j] == 38 {
                            style.fg(color)
                        } else {
                            style.bg(color)
                        };
                        j += 4;
                    }
                    40..=47 => style = style.bg(Color::Indexed(codes[j] - 40)),
                    49 => style = style.bg(base.bg.unwrap_or(Color::Reset)),
                    _ => {}
                }
                j += 1;
            }
            rest = &tail[n + 1..];
        }
        spans.push(Span::styled(rest.to_owned(), style));
        Line::from(spans)
    }
    /// Render a tool summary from observed label/value pairs, without inventing counts.
    pub fn timing_color(category: &str) -> Color {
        match category.trim().to_ascii_lowercase().as_str() {
            "import" => Color::LightMagenta,
            "transform" => Color::LightBlue,
            "tests" | "test" => Color::LightGreen,
            "worker" | "workers" => Color::Gray,
            "setup" => Color::LightCyan,
            "environment" => Color::LightYellow,
            _ => Color::White,
        }
    }

    /// Render measured tool summary rows.
    pub fn test_summary(tool: &str, rows: &[(String, String)], width: u16) -> Vec<Line<'static>> {
        test_summary_animated(tool, rows, width, 1.0)
    }

    /// Reveal the measured bar without changing its final proportions or layout.
    pub fn test_summary_animated(
        tool: &str,
        rows: &[(String, String)],
        width: u16,
        progress: f64,
    ) -> Vec<Line<'static>> {
        let mut lines = vec![centered_label(
            width,
            &tool.to_uppercase(),
            Color::LightCyan,
        )];
        // Only compact summaries with unambiguous, fully reported success counts.
        let passed = |label: &str| -> Option<u64> {
            let value = &rows.iter().find(|(key, _)| key == label)?.1;
            let (count, total) = value.split_once(" passed (")?;
            let count = count.parse::<u64>().ok()?;
            (total.strip_suffix(')')?.parse::<u64>().ok()? == count).then_some(count)
        };
        let duration = rows
            .iter()
            .find(|(key, _)| key == "Duration")
            .map(|(_, value)| value.split_whitespace().next().unwrap_or(""));
        let metrics = passed("Tests").zip(passed("Test Files")).zip(duration);
        let compact = if let Some(((tests, files), duration)) = metrics {
            let values = [
                format!("{tests} passed"),
                format!("{files} files"),
                duration.to_owned(),
            ];
            let needed = values.iter().map(|value| value.len()).sum::<usize>() + 8;
            if tool.eq_ignore_ascii_case("vitest") && needed <= usize::from(width) {
                lines.push(Line::from(vec![
                    Span::styled(
                        format!("  {}", values[0]),
                        Style::default()
                            .fg(Color::LightGreen)
                            .add_modifier(ratatui::style::Modifier::BOLD),
                    ),
                    Span::styled(" · ", Style::default().fg(Color::Gray)),
                    Span::raw(values[1].clone()),
                    Span::styled(" · ", Style::default().fg(Color::Gray)),
                    Span::raw(values[2].clone()),
                ]));
                true
            } else {
                false
            }
        } else {
            false
        };
        for (label, value) in rows {
            if compact && matches!(label.as_str(), "Tests" | "Test Files") {
                continue;
            }
            let color = if value.contains("failed") && !value.starts_with("0 failed") {
                Color::LightRed
            } else if value.contains("passed") || value.contains("successful") {
                Color::LightGreen
            } else {
                Color::Reset
            };
            lines.push(Line::from(vec![
                Span::styled(format!("  {label}: "), Style::default().fg(Color::Gray)),
                Span::styled(value.clone(), Style::default().fg(color)),
            ]));
        }
        // Parse explicit outcome counts; never infer missing outcomes.
        if let Some((_, value)) = rows.iter().find(|(label, _)| label == "Tests") {
            if let Some((counts, total)) = value.rsplit_once(" (") {
                if let Some(total) = total
                    .strip_suffix(')')
                    .and_then(|v| v.parse::<u64>().ok())
                    .filter(|v| *v > 0)
                {
                    let mut outcomes = [0u64; 3];
                    let mut valid = true;
                    for part in counts.split('|') {
                        let mut words = part.split_whitespace();
                        match (
                            words.next().and_then(|v| v.parse::<u64>().ok()),
                            words.next(),
                            words.next(),
                        ) {
                            (Some(n), Some("passed"), None) => outcomes[0] = n,
                            (Some(n), Some("failed"), None) => outcomes[1] = n,
                            (Some(n), Some("skipped"), None) => outcomes[2] = n,
                            _ => valid = false,
                        }
                    }
                    if valid && outcomes.iter().sum::<u64>() == total {
                        let size = width.saturating_sub(4).min(60) as u64;
                        let reveal = (size as f64 * progress.clamp(0.0, 1.0)).round() as u64;
                        let mut spans = vec![Span::raw("  ")];
                        let mut cumulative = 0;
                        let mut previous = 0;
                        for (n, color) in outcomes.into_iter().zip([
                            Color::LightGreen,
                            Color::LightRed,
                            Color::Gray,
                        ]) {
                            cumulative += n;
                            let end = ((cumulative as u128 * size as u128) / total as u128) as u64;
                            let filled = end.min(reveal).saturating_sub(previous.min(reveal));
                            spans.push(Span::styled(
                                "━".repeat(filled as usize),
                                Style::default().fg(color),
                            ));
                            spans.push(Span::styled(
                                "─".repeat((end - previous - filled) as usize),
                                Style::default().fg(Color::DarkGray),
                            ));
                            previous = end;
                        }
                        lines.push(Line::from(spans));
                        lines.push(Line::from(format!(
                            "  {:.0}% passed · {} failed · {} skipped",
                            outcomes[0] as f64 * 100.0 / total as f64,
                            outcomes[1],
                            outcomes[2]
                        )));
                    }
                }
            }
        }
        // Display measured proportions only when the tool reports them.
        if let Some((_, duration)) = rows.iter().find(|(label, _)| label == "Duration") {
            if let Some((_, breakdown)) = duration.split_once('(') {
                let parts: Vec<_> = breakdown
                    .trim_end_matches(')')
                    .split(',')
                    .filter_map(|part| {
                        let (name, percent) = part.trim().rsplit_once(' ')?;
                        let value = percent.strip_suffix('%')?.parse::<u16>().ok()?;
                        Some((name, value))
                    })
                    .collect();
                let total = parts.iter().map(|(_, v)| u32::from(*v)).sum::<u32>();
                // Rounded percentages may not add up to exactly 100.
                if !parts.is_empty() && total > 0 && total.abs_diff(100) <= parts.len() as u32 {
                    let available = width.saturating_sub(4).min(60);
                    let mut spans = vec![Span::raw("  ")];
                    let mut cumulative = 0u32;
                    let mut previous = 0u32;
                    let revealed = (f64::from(available) * progress.clamp(0.0, 1.0)).round() as u32;
                    for (name, value) in &parts {
                        cumulative += u32::from(*value);
                        let end = cumulative * u32::from(available) / total;
                        let filled = end.min(revealed).saturating_sub(previous.min(revealed));
                        spans.push(Span::styled(
                            "━".repeat(filled as usize),
                            Style::default().fg(timing_color(name)),
                        ));
                        spans.push(Span::styled(
                            "─".repeat((end - previous - filled) as usize),
                            Style::default().fg(Color::DarkGray),
                        ));
                        previous = end;
                    }
                    lines.push(Line::from(spans));
                    for (name, value) in &parts {
                        lines.push(Line::from(vec![
                            Span::styled("  ■ ", Style::default().fg(timing_color(name))),
                            Span::raw(format!("{name} {value}%")),
                        ]));
                    }
                }
            }
        }
        lines
    }
    /// A time-based spinner that respects reduced motion.
    pub fn activity_spinner(elapsed: std::time::Duration, reduced: bool) -> &'static str {
        const FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
        if reduced {
            "●"
        } else {
            FRAMES[((elapsed.as_millis() / 100) % 10) as usize]
        }
    }

    /// Case-insensitive subsequence matching for compact selectors.
    pub fn fuzzy_matches(value: &str, query: &str) -> bool {
        let value = value.to_lowercase();
        let query = query.to_lowercase();
        let mut chars = value.chars();
        query.chars().all(|wanted| chars.any(|c| c == wanted))
    }

    /// A dotted separator sized to the viewport, not the terminal's outer border.
    pub fn separator(width: u16) -> Line<'static> {
        Line::styled(
            "┄".repeat(width as usize),
            Style::default().fg(Color::DarkGray),
        )
    }
}
