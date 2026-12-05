//! Shared semantic color tokens for RodLang terminal rendering.
//!
//! Syntax highlighting and evaluated-value rendering intentionally reuse these
//! styles so a string, function or property has one visual identity across the
//! CLI. The palette stores meaning, not parser-specific capture names.

use anstyle::{RgbColor, Style};

pub const DIRECTIVE: Style = RgbColor(192, 132, 252).on_default();
pub const KEYWORD: Style = RgbColor(251, 113, 133).on_default();
pub const FUNCTION: Style = RgbColor(56, 189, 248).on_default();
pub const TYPE: Style = RgbColor(45, 212, 191).on_default();
pub const PARAMETER: Style = RgbColor(253, 224, 71).on_default();
pub const PROPERTY: Style = RgbColor(125, 211, 252).on_default();
pub const VARIABLE: Style = RgbColor(251, 191, 36).on_default();

pub const STRING: Style = RgbColor(134, 239, 172).on_default();
pub const INT: Style = RgbColor(251, 146, 60).on_default();
pub const FLOAT: Style = RgbColor(250, 204, 21).on_default();
pub const BOOL: Style = RgbColor(192, 132, 252).on_default();
pub const NULL: Style = RgbColor(156, 163, 175).on_default();

pub const COMMENT: Style = RgbColor(156, 163, 175).on_default();
pub const OPERATOR: Style = RgbColor(203, 213, 225).on_default();
pub const PUNCTUATION: Style = RgbColor(203, 213, 225).on_default();

/// Render one fragment without changing the caller's ownership model.
pub fn paint(output: &mut String, style: Style, text: &str, color: bool) {
    if color {
        output.push_str(&format!("{style}{text}{style:#}"));
    } else {
        output.push_str(text);
    }
}
