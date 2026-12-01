//! Shared terminal lifecycle for every interactive rodtui component.

use std::io::{self, IsTerminal};

use crossterm::{
    event::{
        DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{Terminal, TerminalOptions, Viewport};

use crate::terminal_backend::TerminalBackend;

/// RAII terminal session that restores raw mode, cursor, paste, and screen state.
pub struct TerminalSession {
    pub terminal: Terminal<TerminalBackend>,
    alternate_screen: bool,
    clear_inline: bool,
}

impl TerminalSession {
    /// Verify a controlling terminal and initialize an inline or fullscreen surface.
    pub fn new(fullscreen: bool, inline_height: u16, error_hint: &str) -> io::Result<Self> {
        if !io::stderr().is_terminal() {
            return Err(io::Error::other(error_hint));
        }

        enable_raw_mode()?;
        if fullscreen {
            if let Err(error) = execute!(io::stderr(), EnterAlternateScreen) {
                let _ = disable_raw_mode();
                return Err(error);
            }
        }

        let backend = TerminalBackend::new();
        let result = if fullscreen {
            Terminal::new(backend)
        } else {
            Terminal::with_options(
                backend,
                TerminalOptions {
                    viewport: Viewport::Inline(inline_height),
                },
            )
        };

        match result {
            Ok(terminal) => {
                // Mouse capture lets fullscreen/inline applications receive wheel events.
                // It is paired with RAII cleanup below just like bracketed paste.
                if let Err(error) =
                    execute!(io::stderr(), EnableBracketedPaste, EnableMouseCapture)
                {
                    let _ = execute!(
                        io::stderr(),
                        DisableMouseCapture,
                        DisableBracketedPaste
                    );
                    if fullscreen {
                        let _ = execute!(io::stderr(), LeaveAlternateScreen);
                    }
                    let _ = disable_raw_mode();
                    return Err(error);
                }
                Ok(Self {
                    terminal,
                    alternate_screen: fullscreen,
                    clear_inline: false,
                })
            }
            Err(error) => {
                if fullscreen {
                    let _ = execute!(io::stderr(), LeaveAlternateScreen);
                }
                let _ = disable_raw_mode();
                Err(error)
            }
        }
    }
    /// Transient widgets clear only their owned viewport before returning output.
    pub fn clear_inline_on_drop(&mut self) {
        self.clear_inline = true;
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        if !self.alternate_screen && self.clear_inline {
            // Ratatui clears the inline viewport and restores its origin.
            let _ = self.terminal.clear();
        }
        let _ = self.terminal.show_cursor();
        let _ = execute!(
            io::stderr(),
            DisableMouseCapture,
            DisableBracketedPaste
        );
        if self.alternate_screen {
            let _ = execute!(io::stderr(), LeaveAlternateScreen);
        }
        let _ = disable_raw_mode();
    }
}
