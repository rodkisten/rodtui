//! Hierarchical menus reuse the existing fuzzy chooser and terminal lifecycle.

use clap::{Args, Parser};
use serde::Deserialize;
use serde_json::Value;
use std::io::{self, Read};

#[derive(Debug, Args)]
pub struct MenuArgs {
    /// JSON or YAML menu file; omit to read the document from stdin.
    #[arg(long)]
    file: Option<std::path::PathBuf>,
    #[arg(long, default_value = "Menu")]
    title: String,
    #[arg(long, default_value = "rod")]
    theme: crate::registry::ThemePreset,
    /// Use the alternate screen instead of the compact inline viewport.
    #[arg(long)]
    fullscreen: bool,
    /// Hide the contextual details panel.
    #[arg(long)]
    no_preview: bool,
}

/// Owned nodes keep the document alive while navigation borrows its children.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    label: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    preview: Option<String>,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    group: String,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    value: Value,
    #[serde(default)]
    children: Vec<Item>,
}

pub enum MenuResult {
    Selected(Value),
    Empty,
    Cancelled,
}

/// A display label is never used as identity; original indices resolve selections.
fn display(item: &Item) -> String {
    let raw = format!(
        "{} {} {} {} {}",
        item.group,
        item.icon,
        item.label,
        item.description,
        if item.children.is_empty() { "" } else { "›" }
    );
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Resolve a path of child indices without cloning the tree.
fn level<'a>(root: &'a [Item], path: &[usize]) -> &'a [Item] {
    path.iter()
        .fold(root, |items, index| items[*index].children.as_slice())
}

/// Compute the largest visible level without allocating a second tree.
fn menu_height(items: &[Item], nested: bool) -> u16 {
    let rows = items.len() + usize::from(nested);
    let own = rows.clamp(1, 10) as u16 + 4;
    items
        .iter()
        .filter(|item| !item.disabled && !item.children.is_empty())
        .fold(own, |height, item| {
            height.max(menu_height(&item.children, true))
        })
}

/// Validate semantic constraints before entering raw terminal mode.
fn collect_diagnostics(
    items: &[Item],
    file: Option<&std::path::Path>,
) -> Vec<crate::diagnostic::Diagnostic> {
    let mut diagnostics = Vec::new();
    // Iterative traversal preserves the document path without recursive validation.
    let mut pending: Vec<_> = items
        .iter()
        .enumerate()
        .rev()
        .map(|(i, item)| (format!("/{i}"), item))
        .collect();
    while let Some((path, item)) = pending.pop() {
        if item.label.trim().is_empty() {
            diagnostics.push(crate::diagnostic::Diagnostic {
                code: "MNU001",
                documentation: crate::diagnostic::documentation("MNU001"),
                title: "Empty menu label".into(),
                file: file.map_or_else(
                    || "<stdin>".into(),
                    |p| {
                        p.display()
                            .to_string()
                            .chars()
                            .map(|c| if c.is_control() { '�' } else { c })
                            .collect()
                    },
                ),
                line: None,
                column: None,
                excerpt: None,
                caret: None,
                context: Vec::new(),
                cause: format!("Item at {path}/label has no visible label."),
                help: "Set label to a non-empty string, for example: label: Build".into(),
                correction: None,
            });
        }
        pending.extend(
            item.children
                .iter()
                .enumerate()
                .rev()
                .map(|(i, child)| (format!("{path}/children/{i}"), child)),
        );
    }
    diagnostics
}

fn validate(items: &[Item], file: Option<&std::path::Path>) -> io::Result<()> {
    match collect_diagnostics(items, file).into_iter().next() {
        Some(error) => Err(io::Error::new(io::ErrorKind::InvalidData, error)),
        None => Ok(()),
    }
}

/// Collect all independent menu semantic failures after successful decoding.
pub(crate) fn validate_all(bytes: &[u8], file: Option<&std::path::Path>) -> io::Result<()> {
    let root: Vec<Item> = crate::config::decode(bytes, file)?;
    let diagnostics = collect_diagnostics(&root, file);
    if diagnostics.is_empty() {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            crate::diagnostic::DiagnosticBatch(diagnostics),
        ))
    }
}

/// Share the exact menu decoding and semantic rules with headless validation.
pub(crate) fn validate_document(bytes: &[u8], file: Option<&std::path::Path>) -> io::Result<()> {
    let root: Vec<Item> = crate::config::decode(bytes, file)?;
    validate(&root, file)
}

pub fn run(args: &MenuArgs) -> io::Result<MenuResult> {
    let reader: Box<dyn Read> = match &args.file {
        Some(path) => Box::new(std::fs::File::open(path)?),
        None => Box::new(io::stdin()),
    };
    let mut source = String::new();
    reader
        .take(16 * 1024 * 1024 + 1)
        .read_to_string(&mut source)?;
    if source.len() > 16 * 1024 * 1024 {
        return Err(io::Error::other("menu exceeds 16 MiB"));
    }
    let root: Vec<Item> = crate::config::decode(source.as_bytes(), args.file.as_deref())?;
    validate(&root, args.file.as_deref())?;
    if root.is_empty() {
        return Ok(MenuResult::Empty);
    }
    // Reserve enough rows for the largest level, including search, border and help.
    // A fixed viewport avoids scrolling the shell on every navigation transition.
    let height = menu_height(&root, false).saturating_add(if args.no_preview { 0 } else { 4 });
    let screen_height = crossterm::terminal::size()?.1;
    let mut session = crate::terminal_session::TerminalSession::new(
        args.fullscreen,
        height.min(screen_height.max(1)),
        "interactive menu requires a terminal",
    )?;
    session.clear_inline_on_drop();
    let mut path = Vec::new();
    let mut titles = vec![args.title.clone()];
    loop {
        let items = level(&root, &path);
        // Preserve original indices, including disabled rows, for stable identity.
        let enabled: Vec<_> = items.iter().enumerate().collect();
        let mut labels: Vec<_> = enabled.iter().map(|(_, item)| display(item)).collect();
        let mut rows: Vec<_> = items
            .iter()
            .map(|item| crate::choose::MenuRow {
                label: &item.label,
                icon: &item.icon,
                group: &item.group,
                description: &item.description,
                disabled: item.disabled,
                children: !item.children.is_empty(),
                preview: if args.no_preview {
                    None
                } else {
                    item.preview.as_deref()
                },
            })
            .collect();
        if !path.is_empty() {
            labels.insert(0, "‹ Back".into());
            rows.insert(
                0,
                crate::choose::MenuRow {
                    label: "‹ Back",
                    icon: "",
                    group: "",
                    description: "",
                    disabled: false,
                    children: false,
                    preview: None,
                },
            );
        }
        if labels.is_empty() {
            return Ok(MenuResult::Empty);
        }
        let title = titles.join(" / ");
        let cli = crate::Cli::try_parse_from([
            "rodtui",
            "choose",
            "--filter",
            "--no-stdin",
            "--title",
            &title,
        ])
        .map_err(io::Error::other)?;
        let crate::Commands::Choose(mut choose_args) = cli.command else {
            return Err(io::Error::other("invalid chooser configuration"));
        };
        choose_args.theme = args.theme;
        choose_args.instruction = Some("↑↓ move · ← back · →/↵ select · Esc cancel".into());
        if rows.iter().any(|row| row.preview.is_some()) {
            choose_args.viewport.width = Some(100);
            choose_args.viewport.height = Some(height);
        }
        choose_args.viewport.fullscreen = args.fullscreen;
        choose_args.viewport.vertical_position = crate::registry::AxisPosition::Start;
        let state =
            crate::choice::ChoiceState::new(labels, &choose_args).map_err(io::Error::other)?;
        match crate::choose::choose_with_navigation(&choose_args, state, &mut session, Some(&rows))?
        {
            crate::choose::ChooseResult::Back => {
                if path.pop().is_some() {
                    titles.pop();
                }
                continue;
            }
            crate::choose::ChooseResult::Cancelled => return Ok(MenuResult::Cancelled),
            crate::choose::ChooseResult::NoMatch => return Ok(MenuResult::Empty),
            crate::choose::ChooseResult::Accepted(outcome) => {
                let index = outcome.selected[0].original_index;
                if !path.is_empty() && index == 0 {
                    path.pop();
                    titles.pop();
                    continue;
                }
                let (original, item) = enabled[index - usize::from(!path.is_empty())];
                if item.disabled {
                    continue;
                }
                if item.children.is_empty() {
                    return Ok(MenuResult::Selected(item.value.clone()));
                }
                path.push(original);
                titles.push(item.label.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_nested_blank_label() {
        let root: Vec<Item> =
            serde_json::from_str(r#"[{"label":"Build","children":[{"label":" "}]}]"#).unwrap();
        let error = validate(&root, None).unwrap_err();
        assert!(error.to_string().contains("MNU001"));
        assert!(error.to_string().contains("/0/children/0/label"));
    }

    #[test]
    fn allows_duplicate_labels_and_disabled_items() {
        let root: Vec<Item> =
            serde_json::from_str(r#"[{"label":"Build"},{"label":"Build","disabled":true}]"#)
                .unwrap();
        assert!(validate(&root, None).is_ok());
    }

    #[test]
    fn resolves_nested_nodes() {
        let root: Vec<Item> =
            serde_json::from_str(r#"[{"label":"Build","children":[{"label":"Test","value":42}]}]"#)
                .unwrap();
        assert_eq!(level(&root, &[0])[0].value, serde_json::json!(42));
    }

    #[test]
    fn display_includes_metadata() {
        let item: Item = serde_json::from_str(
            r#"{"label":"Build","icon":"⚙","group":"CI","description":"Compile"}"#,
        )
        .unwrap();
        assert_eq!(display(&item), "CI ⚙ Build Compile");
    }
}
