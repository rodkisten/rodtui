//! RodTUI public library and CLI runtime.
//!
//! Exposes the unified declarative intermediate representation ([`ir`]),
//! shared styling and semantic themes ([`style`]), CLI command definitions
//! ([`Cli`], [`Commands`]), and the existing interactive components.

pub mod catalog;
pub mod choice;
pub mod choose;
pub mod config;
pub mod config_cli;
pub mod data;
pub mod diagnostic;
pub mod flow;
pub mod form;
pub mod input;
pub mod ir;
pub mod layout;
pub mod menu;
pub mod output;
pub mod registry;
pub mod runtime;
pub mod style;
pub mod table;
pub mod terminal_backend;
pub mod terminal_session;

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
    Table(TableArgs),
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
}

/// Parse CLI arguments from the process environment and return the documented exit code.
pub fn run_cli() -> io::Result<i32> {
    let cli = Cli::parse();
    execute(cli.command)
}

/// Execute an already parsed command, including declarative commands resolved at runtime.
pub fn execute(command: Commands) -> io::Result<i32> {
    match command {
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
            if rows.is_empty() {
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
