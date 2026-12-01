//! Interactive selection widget built with Ratatui and Crossterm.
//!
//! The pure `Selection` state is independent of the terminal, making it easy
//! to test navigation without requiring a real TTY.

use std::{borrow::Cow, collections::HashMap, io, process::Command};

use crate::registry::{ListLayout, PreviewPosition};
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    terminal::size,
};
use ratatui::widgets::{Scrollbar, ScrollbarOrientation, ScrollbarState, Wrap};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Margin, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Padding, Paragraph},
    Frame,
};
use unicode_width::UnicodeWidthStr;

use crate::{
    choice::{ChoiceOutcome, ChoiceState},
    registry::{
        resolve_theme, AxisPosition, ChooseArgs, InstructionMode, TextAlignment, ThemePalette,
    },
    terminal_session::TerminalSession,
};

const FULL_INSTRUCTION: &str = "↑/↓ or j/k: navigate  •  Enter: select  •  Esc/q: cancel";
const COMPACT_INSTRUCTION: &str = "↑↓ move  •  ↵ select  •  esc cancel";
const MINIMAL_INSTRUCTION: &str = "↑↓ move  •  ↵ select";

const FILTER_FULL_INSTRUCTION: &str =
    "type: filter  •  ↑/↓: move  •  Enter: select  •  Esc: cancel";
const FILTER_COMPACT_INSTRUCTION: &str = "type filter  •  ↑↓ move  •  ↵ select";
const FILTER_MINIMAL_INSTRUCTION: &str = "type filter  •  ↑↓  •  ↵";
const MULTI_FULL_INSTRUCTION: &str =
    "↑/↓: move  •  Space/Tab: mark  •  Enter: accept  •  Esc: cancel";
const MULTI_COMPACT_INSTRUCTION: &str = "↑↓ move  •  space mark  •  ↵ accept";
const MULTI_MINIMAL_INSTRUCTION: &str = "↑↓  •  space  •  ↵";

/// Terminal result with distinct success, no-match, and cancellation contracts.
#[derive(Debug)]
pub enum ChooseResult {
    Accepted(ChoiceOutcome),
    NoMatch,
    Cancelled,
    Back,
}

/// Run the complete choose interaction or accept a unique filtered match directly.
/// Caches shell preview outputs so navigating back and forth stays instantaneous.
#[derive(Default)]
struct PreviewCache {
    entries: HashMap<String, String>,
}

impl PreviewCache {
    fn get_or_run(&mut self, template: &str, item: &str) -> &str {
        self.entries
            .entry(item.to_owned())
            .or_insert_with(|| run_preview_command(template, item))
    }
}

fn run_preview_command(template: &str, item: &str) -> String {
    let escaped = shell_escape(item);
    let command_str = if template.contains("{}") {
        template.replace("{}", &escaped)
    } else {
        format!("{template} {escaped}")
    };

    let output = if cfg!(target_os = "windows") {
        Command::new("cmd").args(["/C", &command_str]).output()
    } else {
        Command::new("sh").args(["-c", &command_str]).output()
    };

    match output {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            if !stdout.is_empty() {
                stdout.into_owned()
            } else if !stderr.is_empty() {
                stderr.into_owned()
            } else {
                String::new()
            }
        }
        Err(err) => format!("Preview error: {err}"),
    }
}

fn shell_escape(input: &str) -> String {
    if cfg!(target_os = "windows") {
        format!("\"{}\"", input.replace('"', "\\\""))
    } else {
        format!("'{}'", input.replace('\'', "'\\''"))
    }
}

pub fn choose(args: &ChooseArgs, state: ChoiceState) -> io::Result<ChooseResult> {
    if args.select_1 {
        return Ok(match state.visible_indices().len() {
            0 => ChooseResult::NoMatch,
            1 => ChooseResult::Accepted(
                state
                    .accept()
                    .expect("one visible item always has an accepted outcome"),
            ),
            _ => interactive_choose(args, state)?,
        });
    }
    interactive_choose(args, state)
}

/// Own the terminal event loop while the pure state handles all transitions.
fn interactive_choose(args: &ChooseArgs, state: ChoiceState) -> io::Result<ChooseResult> {
    // Piped stdin is already consumed before this point. Crossterm opens the
    // controlling terminal on Unix, while stderr remains the rendering target.
    let terminal_width = size().map(|(width, _)| width).unwrap_or(80);
    let geometry = Geometry::resolve(args, &state, terminal_width);
    let mut session = TerminalSession::new(
        args.viewport.fullscreen,
        geometry.viewport_height,
        "interactive choose requires stderr connected to a terminal; use --select-1 for noninteractive selection",
    )?;
    choose_in_session(args, state, &mut session)
}

/// Reuse an existing viewport across hierarchical menu transitions.
pub(crate) fn choose_in_session(
    args: &ChooseArgs,
    state: ChoiceState,
    session: &mut TerminalSession,
) -> io::Result<ChooseResult> {
    choose_with_navigation(args, state, session, None)
}

/// Menu navigation shares the chooser event loop without changing choose semantics.
pub(crate) fn choose_with_navigation(
    args: &ChooseArgs,
    mut state: ChoiceState,
    session: &mut TerminalSession,
    menu: Option<&[MenuRow<'_>]>,
) -> io::Result<ChooseResult> {
    let terminal_width = size().map(|(width, _)| width).unwrap_or(80);
    let mut geometry = Geometry::resolve(args, &state, terminal_width);
    let theme = resolve_theme(args.theme, &args.style, &args.block);
    let mut list_state = ListState::default().with_selected(selected_cursor(&state));

    let mut preview_cache = PreviewCache::default();
    loop {
        let preview_text = args.preview.as_deref().and_then(|cmd| {
            let cursor = selected_cursor(&state)?;
            let original_index = *state.visible_indices().get(cursor)?;
            let item = state.items().get(original_index)?;
            Some(preview_cache.get_or_run(cmd, item).to_owned())
        });
        session.terminal.draw(|frame| {
            if menu.is_some() {
                render(frame, args, &state, geometry, theme, &mut list_state, menu);
            } else {
                render_choose(
                    frame,
                    args,
                    &state,
                    geometry,
                    theme,
                    &mut list_state,
                    preview_text.as_deref(),
                );
            }
        })?;

        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                let control = key.modifiers.contains(KeyModifiers::CONTROL);
                match key.code {
                    KeyCode::Down | KeyCode::Char('n') if control => state.next(),
                    KeyCode::Up | KeyCode::Char('p') if control => state.previous(),
                    KeyCode::Down => state.next(),
                    KeyCode::Up => state.previous(),
                    KeyCode::Left if menu.is_some() => return Ok(ChooseResult::Back),
                    KeyCode::Right if menu.is_some() => {
                        if let Some(outcome) = state.accept().filter(|outcome| {
                            menu.is_none_or(|rows| {
                                !rows[outcome.selected[0].original_index].disabled
                            })
                        }) {
                            return Ok(ChooseResult::Accepted(outcome));
                        }
                    }
                    KeyCode::Enter if menu.is_some() && state.visible_indices().is_empty() => {}
                    KeyCode::Enter
                        if menu.is_some()
                            && state.accept().is_some_and(|outcome| {
                                menu.unwrap()[outcome.selected[0].original_index].disabled
                            }) => {}
                    KeyCode::Enter => {
                        return Ok(state
                            .accept()
                            .map(ChooseResult::Accepted)
                            .unwrap_or(ChooseResult::NoMatch));
                    }
                    KeyCode::Esc => return Ok(ChooseResult::Cancelled),
                    KeyCode::Char('c') if control => return Ok(ChooseResult::Cancelled),
                    KeyCode::Char('u') if control => state.clear_query(),
                    KeyCode::Backspace => state.pop_query(),
                    KeyCode::Tab if state.multi() => {
                        state.toggle_current();
                        state.next();
                    }
                    KeyCode::BackTab if state.multi() => {
                        state.toggle_current();
                        state.previous();
                    }
                    KeyCode::Char(' ') if state.multi() && !state.filter_enabled() => {
                        state.toggle_current();
                    }
                    KeyCode::Char(character) if state.filter_enabled() && !control => {
                        state.push_query(character);
                    }
                    KeyCode::Char('j') if !state.filter_enabled() => state.next(),
                    KeyCode::Char('k') if !state.filter_enabled() => state.previous(),
                    KeyCode::Char('q') if !state.filter_enabled() => {
                        return Ok(ChooseResult::Cancelled);
                    }
                    _ => {}
                }
            }
            Event::Paste(text) => state.append_query(&text),
            Event::Resize(width, _) => {
                geometry = Geometry::resolve(args, &state, width);
            }
            _ => {}
        }

        list_state.select(selected_cursor(&state));
    }
}

fn selected_cursor(state: &ChoiceState) -> Option<usize> {
    (!state.visible_indices().is_empty()).then_some(state.cursor())
}

/// Resolved cell geometry, calculated before rendering to keep layout deterministic.
#[derive(Debug, Clone, Copy)]
struct Geometry {
    width: u16,
    viewport_height: u16,
    instructions: bool,
}

impl Geometry {
    fn resolve(args: &ChooseArgs, state: &ChoiceState, terminal_width: u16) -> Self {
        let border = args.block.border.inset();
        let prompt_width = UnicodeWidthStr::width(args.prompt.as_str()) as u16;
        let longest_item = state
            .items()
            .iter()
            .map(|item| UnicodeWidthStr::width(item.as_str()) as u16)
            .max()
            .unwrap_or(0);
        let list_width = longest_item
            .saturating_add(prompt_width)
            .saturating_add(args.block.padding.saturating_mul(2))
            .saturating_add(border);
        let title_width = (UnicodeWidthStr::width(args.title.as_str()) as u16)
            .saturating_add(args.block.padding.saturating_mul(2))
            .saturating_add(border);
        let preferred_instruction = preferred_instruction(args, state);
        let instruction_width = if args.no_instructions {
            0
        } else {
            UnicodeWidthStr::width(preferred_instruction) as u16
        };
        let base_natural_width = list_width
            .max(title_width)
            .max(instruction_width)
            .clamp(24, 72);
        let natural_width = if args.preview.is_some() {
            base_natural_width.saturating_mul(2).min(terminal_width)
        } else {
            base_natural_width
        };
        let width = args
            .viewport
            .width
            .unwrap_or(natural_width)
            .clamp(1, terminal_width.max(1));

        let instructions = instruction_text(args, state, width).is_some();
        let natural_list_height = (state.items().len() as u16).clamp(1, 10);
        let search_height = u16::from(state.filter_enabled());
        let mut natural_panel_height = natural_list_height
            .saturating_add(search_height)
            .saturating_add(border);
        if args.preview.is_some()
            && matches!(
                args.preview_position,
                PreviewPosition::Top | PreviewPosition::Bottom
            )
        {
            natural_panel_height = natural_panel_height.saturating_add(6);
        }
        let requested_total = args
            .viewport
            .height
            .unwrap_or_else(|| natural_panel_height.saturating_add(u16::from(instructions)));
        let minimum_height = border
            .saturating_add(1)
            .saturating_add(search_height)
            .saturating_add(u16::from(instructions));
        let viewport_height = requested_total.max(minimum_height);
        Self {
            width,
            viewport_height,
            instructions,
        }
    }
}

/// Borrow presentation metadata independently of the searchable record.
pub(crate) struct MenuRow<'a> {
    pub label: &'a str,
    pub icon: &'a str,
    pub group: &'a str,
    pub description: &'a str,
    pub disabled: bool,
    pub children: bool,
    pub preview: Option<&'a str>,
}

/// Render the component from typed arguments without reading terminal events.
fn render(
    frame: &mut Frame<'_>,
    args: &ChooseArgs,
    state: &ChoiceState,
    geometry: Geometry,
    theme: ThemePalette,
    list_state: &mut ListState,
    menu: Option<&[MenuRow<'_>]>,
) {
    let area = frame.area();
    frame.render_widget(
        Block::default().style(Style::default().bg(theme.background)),
        area,
    );

    let content_height = geometry.viewport_height.min(area.height);
    let content = positioned_rect(
        area,
        geometry.width.min(area.width),
        content_height,
        args.viewport.position,
        if args.viewport.fullscreen {
            args.viewport.vertical_position
        } else {
            AxisPosition::Start
        },
    );
    frame.render_widget(Clear, content);

    let chunks = if geometry.instructions && content.height > 1 {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(1), Constraint::Length(1)])
            .split(content)
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(1), Constraint::Length(0)])
            .split(content)
    };

    let borders = if args.block.border.ratatui().is_some() {
        Borders::ALL
    } else {
        Borders::NONE
    };
    let status = if state.multi() {
        format!(
            "{}/{} · {} selected ",
            state.visible_indices().len(),
            state.items().len(),
            state.selected_count()
        )
    } else if state.filter_enabled() {
        format!("{}/{} ", state.visible_indices().len(), state.items().len())
    } else {
        String::new()
    };
    let mut block = Block::default()
        .title(args.title.as_str())
        .title_alignment(match args.block.title_alignment {
            TextAlignment::Left => Alignment::Left,
            TextAlignment::Center => Alignment::Center,
            TextAlignment::Right => Alignment::Right,
        })
        .title_style(
            Style::default()
                .fg(theme.title)
                .add_modifier(Modifier::BOLD),
        )
        .borders(borders)
        .border_style(Style::default().fg(theme.border))
        .padding(Padding::horizontal(args.block.padding))
        .style(Style::default().fg(theme.foreground).bg(theme.background));
    if !status.is_empty() {
        block = block.title(Line::from(status).right_aligned());
    }
    if let Some(border_type) = args.block.border.ratatui() {
        block = block.border_type(border_type);
    }

    let body = block.inner(chunks[0]);
    frame.render_widget(block, chunks[0]);
    let body_chunks = if state.filter_enabled() && body.height > 1 {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Min(1)])
            .split(body)
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(0), Constraint::Min(1)])
            .split(body)
    };

    if state.filter_enabled() && body_chunks[0].height > 0 {
        let query = if state.query().is_empty() {
            Span::styled("type to filter…", Style::default().fg(theme.muted))
        } else {
            Span::styled(state.query(), Style::default().fg(theme.foreground))
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    "⌕ ",
                    Style::default()
                        .fg(theme.title)
                        .add_modifier(Modifier::BOLD),
                ),
                query,
                Span::styled("▏", Style::default().fg(theme.selected_background)),
            ]))
            .style(Style::default().bg(theme.background)),
            body_chunks[0],
        );
    }

    // Split the available list area only when previews are enabled for this level.
    let list_area =
        if let Some(rows) = menu.filter(|rows| rows.iter().any(|row| row.preview.is_some())) {
            let available = body_chunks[1];
            if available.height >= 5 && available.width >= 20 {
                let wide = available.width >= 60;
                let panels = Layout::default()
                    .direction(if wide {
                        Direction::Horizontal
                    } else {
                        Direction::Vertical
                    })
                    .constraints(if wide {
                        [Constraint::Percentage(55), Constraint::Percentage(45)]
                    } else {
                        [Constraint::Min(2), Constraint::Length(4)]
                    })
                    .split(available);
                let current = state
                    .visible_indices()
                    .get(state.cursor())
                    .map(|index| &rows[*index]);
                let preview = current
                    .and_then(|row| {
                        row.preview
                            .or_else(|| (!row.description.is_empty()).then_some(row.description))
                    })
                    .unwrap_or("No matches");
                // Preserve line breaks but sanitize terminal control characters.
                let lines: Vec<_> = preview
                    .lines()
                    .map(|line| Line::from(display_record(line)))
                    .collect();
                frame.render_widget(
                    Paragraph::new(lines)
                        .block(
                            Block::default()
                                .title(" Details ")
                                .borders(Borders::ALL)
                                .border_style(Style::default().fg(theme.border)),
                        )
                        .style(Style::default().fg(theme.muted))
                        .wrap(ratatui::widgets::Wrap { trim: false }),
                    panels[1],
                );
                panels[0]
            } else {
                available
            }
        } else {
            body_chunks[1]
        };

    let rows = state.visible_indices().iter().map(|original_index| {
        let selected = state.is_selected(*original_index);
        let marker = if state.multi() {
            if selected {
                args.selected_prefix.as_str()
            } else {
                args.unselected_prefix.as_str()
            }
        } else {
            ""
        };
        let marker_style = if selected {
            Style::default()
                .fg(theme.title)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.muted)
        };
        if let Some(rows) = menu {
            let row = &rows[*original_index];
            let muted = Style::default().fg(theme.muted);
            let label_style = if row.disabled {
                muted.add_modifier(Modifier::DIM)
            } else {
                Style::default()
            };
            return ListItem::new(Line::from(vec![
                Span::styled(
                    if row.group.is_empty() {
                        String::new()
                    } else {
                        format!("{} · ", display_record(row.group))
                    },
                    muted,
                ),
                Span::styled(
                    if row.icon.is_empty() {
                        String::new()
                    } else {
                        format!("{} ", display_record(row.icon))
                    },
                    Style::default().fg(theme.title),
                ),
                Span::styled(display_record(row.label), label_style),
                Span::styled(
                    if row.description.is_empty() {
                        String::new()
                    } else {
                        format!("  {}", display_record(row.description))
                    },
                    muted,
                ),
                Span::styled(
                    if row.disabled {
                        "  ⊘"
                    } else if row.children {
                        "  ›"
                    } else {
                        ""
                    },
                    muted,
                ),
            ]));
        }
        let item = ListItem::new(Line::from(vec![
            Span::styled(marker, marker_style),
            Span::raw(display_record(&state.items()[*original_index])),
        ]));
        if selected {
            item.style(
                Style::default()
                    .fg(theme.title)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            item
        }
    });
    let list = List::new(rows)
        .highlight_symbol(args.prompt.as_str())
        .highlight_spacing(args.style.highlight_spacing.into())
        .highlight_style(
            Style::default()
                .fg(theme.selected_foreground)
                .bg(theme.selected_background)
                .add_modifier(Modifier::BOLD),
        );
    if state.visible_indices().is_empty() {
        frame.render_widget(
            Paragraph::new("No matches")
                .alignment(Alignment::Center)
                .style(Style::default().fg(theme.muted).bg(theme.background)),
            list_area,
        );
    } else {
        frame.render_stateful_widget(list, list_area, list_state);
    }

    if geometry.instructions && chunks[1].height > 0 {
        let instruction = instruction_text(args, state, content.width)
            .expect("geometry reserves a row only when instruction text exists");
        frame.render_widget(
            Paragraph::new(instruction.as_ref())
                .alignment(Alignment::Center)
                .style(Style::default().fg(theme.muted).bg(theme.background)),
            chunks[1],
        );
    }
}

fn render_choose(
    frame: &mut Frame<'_>,
    args: &ChooseArgs,
    state: &ChoiceState,
    geometry: Geometry,
    theme: ThemePalette,
    list_state: &mut ListState,
    preview_text: Option<&str>,
) {
    let area = frame.area();
    frame.render_widget(
        Block::default().style(Style::default().bg(theme.background)),
        area,
    );

    let content_height = geometry.viewport_height.min(area.height);
    let content = positioned_rect(
        area,
        geometry.width.min(area.width),
        content_height,
        args.viewport.position,
        if args.viewport.fullscreen {
            args.viewport.vertical_position
        } else {
            AxisPosition::Start
        },
    );
    frame.render_widget(Clear, content);

    let chunks = if geometry.instructions && content.height > 1 {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(1), Constraint::Length(1)])
            .split(content)
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(1), Constraint::Length(0)])
            .split(content)
    };

    let (list_pane, preview_pane) = if args.preview.is_some() {
        let ratio = args.preview_size.clamp(10, 90);
        match args.preview_position {
            PreviewPosition::Right => {
                let panes = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([
                        Constraint::Percentage(100 - ratio),
                        Constraint::Percentage(ratio),
                    ])
                    .split(chunks[0]);
                (panes[0], Some(panes[1]))
            }
            PreviewPosition::Left => {
                let panes = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([
                        Constraint::Percentage(ratio),
                        Constraint::Percentage(100 - ratio),
                    ])
                    .split(chunks[0]);
                (panes[1], Some(panes[0]))
            }
            PreviewPosition::Bottom => {
                let panes = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([
                        Constraint::Percentage(100 - ratio),
                        Constraint::Percentage(ratio),
                    ])
                    .split(chunks[0]);
                (panes[0], Some(panes[1]))
            }
            PreviewPosition::Top => {
                let panes = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([
                        Constraint::Percentage(ratio),
                        Constraint::Percentage(100 - ratio),
                    ])
                    .split(chunks[0]);
                (panes[1], Some(panes[0]))
            }
        }
    } else {
        (chunks[0], None)
    };

    let borders = if args.block.border.ratatui().is_some() {
        Borders::ALL
    } else {
        Borders::NONE
    };
    let status = if state.multi() {
        format!(
            "{}/{} · {} selected ",
            state.visible_indices().len(),
            state.items().len(),
            state.selected_count()
        )
    } else if state.filter_enabled() {
        format!("{}/{} ", state.visible_indices().len(), state.items().len())
    } else {
        String::new()
    };
    let mut block = Block::default()
        .title(args.title.as_str())
        .title_alignment(match args.block.title_alignment {
            TextAlignment::Left => Alignment::Left,
            TextAlignment::Center => Alignment::Center,
            TextAlignment::Right => Alignment::Right,
        })
        .title_style(
            Style::default()
                .fg(theme.title)
                .add_modifier(Modifier::BOLD),
        )
        .borders(borders)
        .border_style(Style::default().fg(theme.border))
        .padding(Padding::horizontal(args.block.padding))
        .style(Style::default().fg(theme.foreground).bg(theme.background));
    if !status.is_empty() {
        block = block.title(Line::from(status).right_aligned());
    }
    if let Some(border_type) = args.block.border.ratatui() {
        block = block.border_type(border_type);
    }

    let body = block.inner(list_pane);
    frame.render_widget(block, list_pane);

    let (search_area, items_area) = if state.filter_enabled() && body.height > 1 {
        match args.layout {
            ListLayout::Reverse => {
                let parts = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Length(1), Constraint::Min(1)])
                    .split(body);
                (parts[0], parts[1])
            }
            ListLayout::Default => {
                let parts = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Min(1), Constraint::Length(1)])
                    .split(body);
                (parts[1], parts[0])
            }
        }
    } else {
        (Rect::default(), body)
    };

    if state.filter_enabled() && search_area.height > 0 {
        let query = if state.query().is_empty() {
            Span::styled("type to filter…", Style::default().fg(theme.muted))
        } else {
            Span::styled(state.query(), Style::default().fg(theme.foreground))
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    "⌕ ",
                    Style::default()
                        .fg(theme.prompt)
                        .add_modifier(Modifier::BOLD),
                ),
                query,
                Span::styled("▏", Style::default().fg(theme.selected_background)),
            ]))
            .style(Style::default().bg(theme.background)),
            search_area,
        );
    }

    let active_cursor = selected_cursor(state);

    let rows = state
        .visible_indices()
        .iter()
        .enumerate()
        .map(|(visible_idx, original_index)| {
            let selected = state.is_selected(*original_index);
            let is_active = active_cursor == Some(visible_idx);
            let marker = if state.multi() {
                if selected {
                    args.selected_prefix.as_str()
                } else {
                    args.unselected_prefix.as_str()
                }
            } else {
                ""
            };
            let marker_style = if selected {
                Style::default()
                    .fg(theme.title)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.muted)
            };

            let text = display_record(&state.items()[*original_index]);
            let match_color = if is_active {
                theme.selected_match_foreground
            } else {
                theme.match_foreground
            };

            let mut spans = vec![Span::styled(marker, marker_style)];
            spans.extend(highlight_indexed_spans(
                &text,
                state.match_indices(visible_idx),
                Style::default()
                    .fg(match_color)
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            ));

            let item = ListItem::new(Line::from(spans));
            if selected {
                item.style(
                    Style::default()
                        .fg(theme.title)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                item
            }
        });

    let list = List::new(rows)
        .highlight_symbol(Span::styled(
            args.prompt.as_str(),
            Style::default()
                .fg(theme.prompt)
                .add_modifier(Modifier::BOLD),
        ))
        .highlight_spacing(args.style.highlight_spacing.into())
        .highlight_style(
            Style::default()
                .fg(theme.selected_foreground)
                .bg(theme.selected_background)
                .add_modifier(Modifier::BOLD),
        );

    if state.visible_indices().is_empty() {
        frame.render_widget(
            Paragraph::new("No matches")
                .alignment(Alignment::Center)
                .style(Style::default().fg(theme.muted).bg(theme.background)),
            items_area,
        );
    } else {
        frame.render_stateful_widget(list, items_area, list_state);

        if args.style.scrollbar && state.visible_indices().len() > items_area.height as usize {
            let mut scroll_state = ScrollbarState::new(state.visible_indices().len())
                .position(active_cursor.unwrap_or(0));
            let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .track_symbol(Some("│"))
                .thumb_symbol("█")
                .style(Style::default().fg(theme.border));
            frame.render_stateful_widget(scrollbar, items_area, &mut scroll_state);
        }
    }

    if let Some(p_area) = preview_pane {
        let mut preview_block = Block::default()
            .title(" Preview ")
            .title_style(
                Style::default()
                    .fg(theme.title)
                    .add_modifier(Modifier::BOLD),
            )
            .borders(borders)
            .border_style(Style::default().fg(theme.border))
            .padding(Padding::horizontal(args.block.padding))
            .style(Style::default().fg(theme.foreground).bg(theme.background));
        if let Some(border_type) = args.block.border.ratatui() {
            preview_block = preview_block.border_type(border_type);
        }

        let content = preview_text.unwrap_or("");
        let mut paragraph = Paragraph::new(content)
            .block(preview_block)
            .style(Style::default().fg(theme.foreground).bg(theme.background));
        if args.preview_wrap {
            paragraph = paragraph.wrap(Wrap { trim: false });
        }
        frame.render_widget(paragraph, p_area);
    }

    if geometry.instructions && chunks[1].height > 0 {
        let instruction = instruction_text(args, state, content.width)
            .expect("geometry reserves a row only when instruction text exists");
        frame.render_widget(
            Paragraph::new(instruction.as_ref())
                .alignment(Alignment::Center)
                .style(Style::default().fg(theme.muted).bg(theme.background)),
            chunks[1],
        );
    }
}

fn highlight_indexed_spans(
    text: &str,
    indices: &[u32],
    highlight_style: Style,
) -> Vec<Span<'static>> {
    if indices.is_empty() {
        return vec![Span::raw(text.to_owned())];
    }

    let mut spans = Vec::new();
    let mut next_match = 0;
    let mut plain_start = 0;

    for (char_idx, (byte_idx, ch)) in text.char_indices().enumerate() {
        if indices.get(next_match).copied() == Some(char_idx as u32) {
            if plain_start < byte_idx {
                spans.push(Span::raw(text[plain_start..byte_idx].to_owned()));
            }
            let next_byte = byte_idx + ch.len_utf8();
            spans.push(Span::styled(
                text[byte_idx..next_byte].to_owned(),
                highlight_style,
            ));
            plain_start = next_byte;
            next_match += 1;
        }
    }

    if plain_start < text.len() {
        spans.push(Span::raw(text[plain_start..].to_owned()));
    }

    spans
}

/// Select instruction copy that fits the resolved component width.
fn instruction_text<'a>(
    args: &'a ChooseArgs,
    state: &ChoiceState,
    width: u16,
) -> Option<Cow<'a, str>> {
    if args.no_instructions || matches!(args.instruction_mode, InstructionMode::Hidden) {
        return None;
    }
    if let Some(custom) = args.instruction.as_deref() {
        return (!custom.is_empty()).then_some(Cow::Borrowed(custom));
    }

    let (full, compact, minimal) = instruction_variants(state);
    let text = match args.instruction_mode {
        InstructionMode::Full => full,
        InstructionMode::Compact => compact,
        InstructionMode::Minimal => minimal,
        InstructionMode::Hidden => return None,
        InstructionMode::Auto => {
            if width >= UnicodeWidthStr::width(full) as u16 {
                full
            } else if width >= UnicodeWidthStr::width(compact) as u16 {
                compact
            } else {
                minimal
            }
        }
    };
    Some(Cow::Borrowed(text))
}

fn preferred_instruction<'a>(args: &'a ChooseArgs, state: &ChoiceState) -> &'a str {
    if let Some(custom) = args.instruction.as_deref() {
        return custom;
    }
    let (full, compact, minimal) = instruction_variants(state);
    match args.instruction_mode {
        InstructionMode::Auto | InstructionMode::Full => full,
        InstructionMode::Compact => compact,
        InstructionMode::Minimal => minimal,
        InstructionMode::Hidden => "",
    }
}

fn instruction_variants(state: &ChoiceState) -> (&'static str, &'static str, &'static str) {
    if state.multi() && state.filter_enabled() {
        (
            "type: filter  •  ↑/↓: move  •  Tab: mark  •  Enter: accept",
            "type filter  •  Tab mark  •  ↵ accept",
            "Tab mark  •  ↵ accept",
        )
    } else if state.multi() {
        (
            MULTI_FULL_INSTRUCTION,
            MULTI_COMPACT_INSTRUCTION,
            MULTI_MINIMAL_INSTRUCTION,
        )
    } else if state.filter_enabled() {
        (
            FILTER_FULL_INSTRUCTION,
            FILTER_COMPACT_INSTRUCTION,
            FILTER_MINIMAL_INSTRUCTION,
        )
    } else {
        (FULL_INSTRUCTION, COMPACT_INSTRUCTION, MINIMAL_INSTRUCTION)
    }
}

/// Keep control characters in output records while rendering inert text in the TUI.
fn display_record(value: &str) -> Cow<'_, str> {
    if !value.chars().any(char::is_control) {
        return Cow::Borrowed(value);
    }
    Cow::Owned(
        value
            .chars()
            .map(|ch| if ch.is_control() { '�' } else { ch })
            .collect(),
    )
}

/// Position a rectangle without allocating a nested layout tree.
fn positioned_rect(
    area: Rect,
    width: u16,
    height: u16,
    horizontal: AxisPosition,
    vertical: AxisPosition,
) -> Rect {
    let x = aligned_offset(area.width, width, horizontal);
    let y = aligned_offset(area.height, height, vertical);
    Rect::new(
        area.x.saturating_add(x),
        area.y.saturating_add(y),
        width,
        height,
    )
    .inner(Margin::new(0, 0))
}

/// Calculate the free space before an aligned child rectangle.
fn aligned_offset(available: u16, requested: u16, position: AxisPosition) -> u16 {
    let free = available.saturating_sub(requested);
    match position {
        AxisPosition::Start => 0,
        AxisPosition::Center => free / 2,
        AxisPosition::End => free,
    }
}
