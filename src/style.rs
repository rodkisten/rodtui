//! Shared declarative styling, semantic color tokens, themes, and utility classes.
//!
//! All widgets, layouts, and CLI flags resolve through this module so defaults,
//! theme presets, utility classes, and explicit overrides follow one deterministic
//! precedence rule without duplicating Ratatui style mapping.

use std::{collections::BTreeSet, str::FromStr};

use ratatui::{
    layout::Alignment,
    style::{Color, Modifier, Style},
    widgets::{BorderType, Borders, Padding},
};
use serde::{Deserialize, Serialize};

/// Semantic color tokens exposed to declarative documents, themes, and utility classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SemanticToken {
    Background,
    Foreground,
    Primary,
    Secondary,
    Accent,
    Muted,
    Border,
    Success,
    Warning,
    Destructive,
    Info,
}

impl SemanticToken {
    /// Parse a token name using case-insensitive matching.
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "background" | "bg" => Some(Self::Background),
            "foreground" | "fg" => Some(Self::Foreground),
            "primary" => Some(Self::Primary),
            "secondary" => Some(Self::Secondary),
            "accent" => Some(Self::Accent),
            "muted" => Some(Self::Muted),
            "border" => Some(Self::Border),
            "success" => Some(Self::Success),
            "warning" => Some(Self::Warning),
            "destructive" | "danger" | "error" => Some(Self::Destructive),
            "info" => Some(Self::Info),
            _ => None,
        }
    }
}

/// Terminal color capability tier used to degrade RGB values conservatively.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ColorSupport {
    #[default]
    TrueColor,
    Ansi256,
    Ansi16,
    NoColor,
}

impl ColorSupport {
    /// Detect terminal color capability conservatively from standard environment variables.
    pub fn detect() -> Self {
        if std::env::var_os("NO_COLOR").is_some() {
            return Self::NoColor;
        }
        let colorterm = std::env::var("COLORTERM")
            .unwrap_or_default()
            .to_ascii_lowercase();
        if colorterm.contains("truecolor") || colorterm.contains("24bit") {
            return Self::TrueColor;
        }
        let term = std::env::var("TERM")
            .unwrap_or_default()
            .to_ascii_lowercase();
        if term == "dumb" {
            return Self::NoColor;
        }
        if term.contains("256color") || term.contains("kitty") || term.contains("wezterm") {
            return Self::Ansi256;
        }
        Self::Ansi16
    }

    /// Downgrade a Ratatui color to the closest representation supported by this tier.
    pub fn adapt(self, color: Color) -> Color {
        match (self, color) {
            (Self::NoColor, _) => Color::Reset,
            (Self::TrueColor, c) => c,
            (Self::Ansi256, Color::Rgb(r, g, b)) => Color::Indexed(rgb_to_ansi256(r, g, b)),
            (Self::Ansi256, c) => c,
            (Self::Ansi16, Color::Rgb(r, g, b)) => rgb_to_ansi16(r, g, b),
            (Self::Ansi16, Color::Indexed(idx)) => ansi256_to_ansi16(idx),
            (Self::Ansi16, c) => c,
        }
    }
}

/// Map 24-bit RGB into the 216-color xterm cube or 24-step grayscale ramp.
fn rgb_to_ansi256(r: u8, g: u8, b: u8) -> u8 {
    if r == g && g == b {
        if r < 8 {
            return 16;
        }
        if r > 248 {
            return 231;
        }
        return 232 + (((u16::from(r) - 8) * 24) / 247) as u8;
    }
    let to_cube = |c: u8| ((u16::from(c) * 5) / 255) as u8;
    16 + 36 * to_cube(r) + 6 * to_cube(g) + to_cube(b)
}

/// Approximate 24-bit RGB into standard 16 ANSI colors for legacy or SSH terminals.
fn rgb_to_ansi16(r: u8, g: u8, b: u8) -> Color {
    let luminance = (u16::from(r) * 30 + u16::from(g) * 59 + u16::from(b) * 11) / 100;
    let bright = luminance > 128;
    let red = r >= 128;
    let green = g >= 128;
    let blue = b >= 128;
    match (bright, red, green, blue) {
        (false, false, false, false) => Color::Black,
        (false, true, false, false) => Color::Red,
        (false, false, true, false) => Color::Green,
        (false, true, true, false) => Color::Yellow,
        (false, false, false, true) => Color::Blue,
        (false, true, false, true) => Color::Magenta,
        (false, false, true, true) => Color::Cyan,
        (false, true, true, true) => Color::Gray,
        (true, false, false, false) => Color::DarkGray,
        (true, true, false, false) => Color::LightRed,
        (true, false, true, false) => Color::LightGreen,
        (true, true, true, false) => Color::LightYellow,
        (true, false, false, true) => Color::LightBlue,
        (true, true, false, true) => Color::LightMagenta,
        (true, false, true, true) => Color::LightCyan,
        (true, true, true, true) => Color::White,
    }
}

fn ansi256_to_ansi16(idx: u8) -> Color {
    match idx {
        0 => Color::Black,
        1 => Color::Red,
        2 => Color::Green,
        3 => Color::Yellow,
        4 => Color::Blue,
        5 => Color::Magenta,
        6 => Color::Cyan,
        7 => Color::Gray,
        8 => Color::DarkGray,
        9 => Color::LightRed,
        10 => Color::LightGreen,
        11 => Color::LightYellow,
        12 => Color::LightBlue,
        13 => Color::LightMagenta,
        14 => Color::LightCyan,
        15 => Color::White,
        16..=231 => {
            let cube = idx - 16;
            let r = (cube / 36) * 51;
            let g = ((cube % 36) / 6) * 51;
            let b = (cube % 6) * 51;
            rgb_to_ansi16(r, g, b)
        }
        232..=255 => {
            let level = (idx - 232) * 10 + 8;
            if level < 64 {
                Color::Black
            } else if level < 128 {
                Color::DarkGray
            } else if level < 192 {
                Color::Gray
            } else {
                Color::White
            }
        }
    }
}

/// Complete semantic theme palette shared across all declarative widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SemanticTheme {
    pub background: Color,
    pub foreground: Color,
    pub primary: Color,
    pub secondary: Color,
    pub accent: Color,
    pub muted: Color,
    pub border: Color,
    pub success: Color,
    pub warning: Color,
    pub destructive: Color,
    pub info: Color,
    pub selected_fg: Color,
    pub selected_bg: Color,
    pub focus_border: Color,
    pub disabled_fg: Color,
}

impl SemanticTheme {
    /// Resolve a semantic token into its theme color.
    pub fn token(self, token: SemanticToken) -> Color {
        match token {
            SemanticToken::Background => self.background,
            SemanticToken::Foreground => self.foreground,
            SemanticToken::Primary => self.primary,
            SemanticToken::Secondary => self.secondary,
            SemanticToken::Accent => self.accent,
            SemanticToken::Muted => self.muted,
            SemanticToken::Border => self.border,
            SemanticToken::Success => self.success,
            SemanticToken::Warning => self.warning,
            SemanticToken::Destructive => self.destructive,
            SemanticToken::Info => self.info,
        }
    }

    /// Adapt every token in the palette to the terminal's real color support.
    pub fn for_support(self, support: ColorSupport) -> Self {
        Self {
            background: support.adapt(self.background),
            foreground: support.adapt(self.foreground),
            primary: support.adapt(self.primary),
            secondary: support.adapt(self.secondary),
            accent: support.adapt(self.accent),
            muted: support.adapt(self.muted),
            border: support.adapt(self.border),
            success: support.adapt(self.success),
            warning: support.adapt(self.warning),
            destructive: support.adapt(self.destructive),
            info: support.adapt(self.info),
            selected_fg: support.adapt(self.selected_fg),
            selected_bg: support.adapt(self.selected_bg),
            focus_border: support.adapt(self.focus_border),
            disabled_fg: support.adapt(self.disabled_fg),
        }
    }
}

/// Named built-in theme presets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeName {
    #[default]
    #[serde(alias = "rod")]
    Default,
    Graphite,
    Minimal,
    Nord,
    Dracula,
    Gruvbox,
    Monochrome,
}

impl FromStr for ThemeName {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "default" | "rod" => Ok(Self::Default),
            "graphite" => Ok(Self::Graphite),
            "minimal" => Ok(Self::Minimal),
            "nord" => Ok(Self::Nord),
            "dracula" => Ok(Self::Dracula),
            "gruvbox" => Ok(Self::Gruvbox),
            "monochrome" => Ok(Self::Monochrome),
            _ => Err(format!(
                "unknown theme {s:?}; expected default, graphite, minimal, nord, dracula, gruvbox, or monochrome"
            )),
        }
    }
}

impl ThemeName {
    /// Return the semantic palette for this preset.
    pub fn palette(self) -> SemanticTheme {
        match self {
            Self::Default => SemanticTheme {
                background: Color::Reset,
                foreground: Color::Rgb(214, 211, 224),
                primary: Color::Rgb(124, 92, 255),
                secondary: Color::Rgb(196, 181, 253),
                accent: Color::Rgb(250, 204, 21),
                muted: Color::Rgb(143, 138, 168),
                border: Color::Rgb(102, 92, 153),
                success: Color::Rgb(74, 222, 128),
                warning: Color::Rgb(250, 204, 21),
                destructive: Color::Rgb(248, 113, 113),
                info: Color::Rgb(56, 189, 248),
                selected_fg: Color::Rgb(255, 255, 255),
                selected_bg: Color::Rgb(124, 92, 255),
                focus_border: Color::Rgb(196, 181, 253),
                disabled_fg: Color::Rgb(100, 96, 120),
            },
            Self::Graphite => SemanticTheme {
                background: Color::Reset,
                foreground: Color::Rgb(228, 228, 231),
                primary: Color::Rgb(161, 161, 170),
                secondary: Color::Rgb(212, 212, 216),
                accent: Color::Rgb(250, 204, 21),
                muted: Color::Rgb(113, 113, 122),
                border: Color::Rgb(82, 82, 91),
                success: Color::Rgb(74, 222, 128),
                warning: Color::Rgb(250, 204, 21),
                destructive: Color::Rgb(248, 113, 113),
                info: Color::Rgb(147, 197, 253),
                selected_fg: Color::Rgb(255, 255, 255),
                selected_bg: Color::Rgb(82, 82, 91),
                focus_border: Color::Rgb(212, 212, 216),
                disabled_fg: Color::Rgb(82, 82, 91),
            },
            Self::Minimal => SemanticTheme {
                background: Color::Reset,
                foreground: Color::Reset,
                primary: Color::Cyan,
                secondary: Color::Blue,
                accent: Color::Yellow,
                muted: Color::DarkGray,
                border: Color::Gray,
                success: Color::Green,
                warning: Color::Yellow,
                destructive: Color::Red,
                info: Color::Cyan,
                selected_fg: Color::Black,
                selected_bg: Color::White,
                focus_border: Color::Cyan,
                disabled_fg: Color::DarkGray,
            },
            Self::Nord => SemanticTheme {
                background: Color::Reset,
                foreground: Color::Rgb(216, 222, 233),
                primary: Color::Rgb(136, 192, 208),
                secondary: Color::Rgb(129, 161, 193),
                accent: Color::Rgb(235, 203, 139),
                muted: Color::Rgb(94, 129, 172),
                border: Color::Rgb(76, 86, 106),
                success: Color::Rgb(163, 190, 140),
                warning: Color::Rgb(235, 203, 139),
                destructive: Color::Rgb(191, 97, 106),
                info: Color::Rgb(136, 192, 208),
                selected_fg: Color::Rgb(46, 52, 64),
                selected_bg: Color::Rgb(136, 192, 208),
                focus_border: Color::Rgb(136, 192, 208),
                disabled_fg: Color::Rgb(76, 86, 106),
            },
            Self::Dracula => SemanticTheme {
                background: Color::Reset,
                foreground: Color::Rgb(248, 248, 242),
                primary: Color::Rgb(189, 147, 249),
                secondary: Color::Rgb(255, 121, 198),
                accent: Color::Rgb(80, 250, 123),
                muted: Color::Rgb(98, 114, 164),
                border: Color::Rgb(98, 114, 164),
                success: Color::Rgb(80, 250, 123),
                warning: Color::Rgb(241, 250, 140),
                destructive: Color::Rgb(255, 85, 85),
                info: Color::Rgb(139, 233, 253),
                selected_fg: Color::Rgb(40, 42, 54),
                selected_bg: Color::Rgb(189, 147, 249),
                focus_border: Color::Rgb(255, 121, 198),
                disabled_fg: Color::Rgb(98, 114, 164),
            },
            Self::Gruvbox => SemanticTheme {
                background: Color::Reset,
                foreground: Color::Rgb(235, 219, 178),
                primary: Color::Rgb(215, 153, 33),
                secondary: Color::Rgb(184, 187, 38),
                accent: Color::Rgb(250, 189, 47),
                muted: Color::Rgb(146, 131, 116),
                border: Color::Rgb(102, 92, 84),
                success: Color::Rgb(184, 187, 38),
                warning: Color::Rgb(250, 189, 47),
                destructive: Color::Rgb(251, 73, 52),
                info: Color::Rgb(131, 165, 152),
                selected_fg: Color::Rgb(40, 40, 40),
                selected_bg: Color::Rgb(215, 153, 33),
                focus_border: Color::Rgb(250, 189, 47),
                disabled_fg: Color::Rgb(102, 92, 84),
            },
            Self::Monochrome => SemanticTheme {
                background: Color::Reset,
                foreground: Color::White,
                primary: Color::White,
                secondary: Color::Gray,
                accent: Color::White,
                muted: Color::DarkGray,
                border: Color::DarkGray,
                success: Color::White,
                warning: Color::Gray,
                destructive: Color::White,
                info: Color::Gray,
                selected_fg: Color::Black,
                selected_bg: Color::White,
                focus_border: Color::White,
                disabled_fg: Color::DarkGray,
            },
        }
    }
}

/// Resolve a color specification against a semantic palette and terminal capability.
pub fn resolve_color(
    spec: &str,
    theme: SemanticTheme,
    support: ColorSupport,
) -> Result<Color, String> {
    let trimmed = spec.trim();
    if let Some(token) = SemanticToken::parse(trimmed) {
        return Ok(support.adapt(theme.token(token)));
    }
    let normalized = trimmed.to_ascii_lowercase();
    let color = match normalized.as_str() {
        "reset" | "default" => Color::Reset,
        "black" => Color::Black,
        "red" => Color::Red,
        "green" => Color::Green,
        "yellow" => Color::Yellow,
        "blue" => Color::Blue,
        "magenta" | "purple" => Color::Magenta,
        "cyan" => Color::Cyan,
        "gray" | "grey" => Color::Gray,
        "dark-gray" | "dark-grey" => Color::DarkGray,
        "light-red" => Color::LightRed,
        "light-green" => Color::LightGreen,
        "light-yellow" => Color::LightYellow,
        "light-blue" => Color::LightBlue,
        "light-magenta" | "light-purple" => Color::LightMagenta,
        "light-cyan" => Color::LightCyan,
        "white" => Color::White,
        _ => {
            if let Some(hex) = normalized.strip_prefix('#') {
                parse_hex_color(hex)?
            } else if let Some(index) = normalized.strip_prefix("ansi:") {
                let idx = index.parse::<u8>().map_err(|_| {
                    format!("ANSI colors must be ansi:0 through ansi:255, got {spec:?}")
                })?;
                Color::Indexed(idx)
            } else {
                return Err(format!(
                    "unknown color {spec:?}; expected a semantic token (primary, success, warning, destructive, info, muted, border, accent, secondary, foreground, background), ANSI name, #RRGGBB, or ansi:N"
                ));
            }
        }
    };
    Ok(support.adapt(color))
}

fn parse_hex_color(hex: &str) -> Result<Color, String> {
    match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16)
                .map_err(|_| format!("invalid hex color #{hex}"))?;
            let g = u8::from_str_radix(&hex[2..4], 16)
                .map_err(|_| format!("invalid hex color #{hex}"))?;
            let b = u8::from_str_radix(&hex[4..6], 16)
                .map_err(|_| format!("invalid hex color #{hex}"))?;
            Ok(Color::Rgb(r, g, b))
        }
        3 => {
            let expand = |slice: &str| {
                u8::from_str_radix(slice, 16)
                    .map(|n| n * 17)
                    .map_err(|_| format!("invalid hex color #{hex}"))
            };
            Ok(Color::Rgb(
                expand(&hex[0..1])?,
                expand(&hex[1..2])?,
                expand(&hex[2..3])?,
            ))
        }
        _ => Err(format!("hex color #{hex} must use #RGB or #RRGGBB")),
    }
}

/// Border rendering family aligned with Ratatui's `BorderType`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BorderStyleKind {
    #[default]
    None,
    Plain,
    Rounded,
    Double,
    Thick,
    QuadrantInside,
    QuadrantOutside,
}

impl FromStr for BorderStyleKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" => Ok(Self::None),
            "plain" => Ok(Self::Plain),
            "rounded" => Ok(Self::Rounded),
            "double" => Ok(Self::Double),
            "thick" => Ok(Self::Thick),
            "quadrant-inside" | "quadrant_inside" => Ok(Self::QuadrantInside),
            "quadrant-outside" | "quadrant_outside" => Ok(Self::QuadrantOutside),
            _ => Err(format!("unknown border style {s:?}")),
        }
    }
}

impl BorderStyleKind {
    pub fn to_ratatui(self) -> Option<BorderType> {
        match self {
            Self::None => None,
            Self::Plain => Some(BorderType::Plain),
            Self::Rounded => Some(BorderType::Rounded),
            Self::Double => Some(BorderType::Double),
            Self::Thick => Some(BorderType::Thick),
            Self::QuadrantInside => Some(BorderType::QuadrantInside),
            Self::QuadrantOutside => Some(BorderType::QuadrantOutside),
        }
    }
}

/// Partial or complete border side configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BorderSides {
    Preset(String),
    List(Vec<String>),
}

impl BorderSides {
    /// Convert configured border side names into Ratatui `Borders` bitflags.
    pub fn to_ratatui(&self) -> Result<Borders, String> {
        let parse_one = |s: &str| {
            match s.trim().to_ascii_lowercase().as_str() {
            "all" => Ok(Borders::ALL),
            "none" => Ok(Borders::NONE),
            "top" => Ok(Borders::TOP),
            "bottom" => Ok(Borders::BOTTOM),
            "left" => Ok(Borders::LEFT),
            "right" => Ok(Borders::RIGHT),
            "horizontal" => Ok(Borders::TOP | Borders::BOTTOM),
            "vertical" => Ok(Borders::LEFT | Borders::RIGHT),
            other => Err(format!(
                "unknown border side {other:?}; expected all, none, top, bottom, left, right, horizontal, or vertical"
            )),
        }
        };
        match self {
            Self::Preset(s) => parse_one(s),
            Self::List(items) => {
                let mut acc = Borders::NONE;
                for item in items {
                    acc |= parse_one(item)?;
                }
                Ok(acc)
            }
        }
    }
}

/// Spacing accepted as uniform `1`, `[vertical, horizontal]`, `[top, right, bottom, left]`, or map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SpacingSpec {
    Uniform(u16),
    Pair([u16; 2]),
    Quad([u16; 4]),
    Sides {
        #[serde(default)]
        top: u16,
        #[serde(default)]
        right: u16,
        #[serde(default)]
        bottom: u16,
        #[serde(default)]
        left: u16,
    },
}

impl Default for SpacingSpec {
    fn default() -> Self {
        Self::Uniform(0)
    }
}

impl SpacingSpec {
    /// Parse CLI spacing strings (`1`, `1,2`, `1,2,3,4`).
    pub fn parse_cli(input: &str) -> Result<Self, String> {
        let parts: Vec<u16> = input
            .split(',')
            .map(|part| {
                part.trim()
                    .parse::<u16>()
                    .map_err(|_| format!("invalid spacing value {part:?} in {input:?}"))
            })
            .collect::<Result<_, _>>()?;
        match parts.as_slice() {
            [v] => Ok(Self::Uniform(*v)),
            [v, h] => Ok(Self::Pair([*v, *h])),
            [t, r, b, l] => Ok(Self::Quad([*t, *r, *b, *l])),
            _ => Err(format!(
                "spacing {input:?} must have 1, 2 (v,h), or 4 (t,r,b,l) integers"
            )),
        }
    }

    /// Resolve spacing into `(top, right, bottom, left)`.
    pub fn edges(self) -> (u16, u16, u16, u16) {
        match self {
            Self::Uniform(v) => (v, v, v, v),
            Self::Pair([v, h]) => (v, h, v, h),
            Self::Quad([t, r, b, l]) => (t, r, b, l),
            Self::Sides {
                top,
                right,
                bottom,
                left,
            } => (top, right, bottom, left),
        }
    }

    pub fn to_padding(self) -> Padding {
        let (top, right, bottom, left) = self.edges();
        Padding::new(left, right, top, bottom)
    }
}

/// Text/content horizontal alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AlignKind {
    Left,
    Center,
    Right,
}

impl FromStr for AlignKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "left" | "start" => Ok(Self::Left),
            "center" => Ok(Self::Center),
            "right" | "end" => Ok(Self::Right),
            _ => Err(format!(
                "unknown alignment {s:?}; expected left, center, or right"
            )),
        }
    }
}

impl From<AlignKind> for Alignment {
    fn from(value: AlignKind) -> Self {
        match value {
            AlignKind::Left => Self::Left,
            AlignKind::Center => Self::Center,
            AlignKind::Right => Self::Right,
        }
    }
}

/// Semantic component style variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StyleVariant {
    Default,
    Primary,
    Secondary,
    Outline,
    Ghost,
    Destructive,
    Success,
    Warning,
    Info,
    Muted,
}

impl FromStr for StyleVariant {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "default" => Ok(Self::Default),
            "primary" => Ok(Self::Primary),
            "secondary" => Ok(Self::Secondary),
            "outline" => Ok(Self::Outline),
            "ghost" => Ok(Self::Ghost),
            "destructive" | "danger" | "error" => Ok(Self::Destructive),
            "success" => Ok(Self::Success),
            "warning" => Ok(Self::Warning),
            "info" => Ok(Self::Info),
            "muted" => Ok(Self::Muted),
            _ => Err(format!("unknown variant {s:?}")),
        }
    }
}

/// Declarative style properties shared by every component in the unified IR.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StyleProps {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bg: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dim: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underline: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverse: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<BorderStyleKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub borders: Option<BorderSides>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_align: Option<AlignKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding: Option<SpacingSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin: Option<SpacingSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<AlignKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<ThemeName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<StyleVariant>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub class: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<Box<StyleProps>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<Box<StyleProps>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled: Option<Box<StyleProps>>,
}

impl StyleProps {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    /// Merge `overlay` onto `self`; defined fields in `overlay` win.
    pub fn merge(&self, overlay: &Self) -> Self {
        Self {
            fg: overlay.fg.clone().or_else(|| self.fg.clone()),
            bg: overlay.bg.clone().or_else(|| self.bg.clone()),
            bold: overlay.bold.or(self.bold),
            italic: overlay.italic.or(self.italic),
            dim: overlay.dim.or(self.dim),
            underline: overlay.underline.or(self.underline),
            reverse: overlay.reverse.or(self.reverse),
            border: overlay.border.or(self.border),
            borders: overlay.borders.clone().or_else(|| self.borders.clone()),
            border_color: overlay
                .border_color
                .clone()
                .or_else(|| self.border_color.clone()),
            border_title: overlay
                .border_title
                .clone()
                .or_else(|| self.border_title.clone()),
            title_align: overlay.title_align.or(self.title_align),
            padding: overlay.padding.or(self.padding),
            margin: overlay.margin.or(self.margin),
            align: overlay.align.or(self.align),
            theme: overlay.theme.or(self.theme),
            variant: overlay.variant.or(self.variant),
            class: if overlay.class.is_empty() {
                self.class.clone()
            } else {
                let mut combined = self.class.clone();
                combined.extend(overlay.class.iter().cloned());
                combined
            },
            selected: overlay.selected.clone().or_else(|| self.selected.clone()),
            focus: overlay.focus.clone().or_else(|| self.focus.clone()),
            disabled: overlay.disabled.clone().or_else(|| self.disabled.clone()),
        }
    }

    /// Validate all color strings, border sides, and utility classes up front.
    pub fn validate(&self) -> Result<(), String> {
        let dummy_theme = ThemeName::Default.palette();
        for color in [
            self.fg.as_deref(),
            self.bg.as_deref(),
            self.border_color.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            resolve_color(color, dummy_theme, ColorSupport::TrueColor)?;
        }
        if let Some(borders) = &self.borders {
            borders.to_ratatui()?;
        }
        for token_list in &self.class {
            for token in token_list.split_whitespace() {
                parse_utility_class(token)?;
            }
        }
        if let Some(selected) = &self.selected {
            selected.validate()?;
        }
        if let Some(focus) = &self.focus {
            focus.validate()?;
        }
        if let Some(disabled) = &self.disabled {
            disabled.validate()?;
        }
        Ok(())
    }
}

/// Result of parsing one utility class token into style/layout adjustments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UtilityEffect {
    Fg(String),
    Bg(String),
    Bold,
    Italic,
    Dim,
    Underline,
    Reverse,
    Padding(SpacingSpec),
    PaddingX(u16),
    PaddingY(u16),
    PaddingTop(u16),
    PaddingRight(u16),
    PaddingBottom(u16),
    PaddingLeft(u16),
    Margin(SpacingSpec),
    MarginX(u16),
    MarginY(u16),
    Gap(u16),
    Border(BorderStyleKind),
    FullWidth,
    FullHeight,
    Truncate,
    Wrap,
    Align(AlignKind),
}

/// Parse one utility class token (e.g. `fg-success`, `bold`, `px-2`, `border-rounded`).
pub fn parse_utility_class(token: &str) -> Result<UtilityEffect, String> {
    let t = token.trim();
    if let Some(color) = t.strip_prefix("fg-") {
        resolve_color(color, ThemeName::Default.palette(), ColorSupport::TrueColor)?;
        return Ok(UtilityEffect::Fg(color.to_owned()));
    }
    if let Some(color) = t.strip_prefix("bg-") {
        resolve_color(color, ThemeName::Default.palette(), ColorSupport::TrueColor)?;
        return Ok(UtilityEffect::Bg(color.to_owned()));
    }
    if let Some(n) = t.strip_prefix("p-").and_then(|v| v.parse::<u16>().ok()) {
        return Ok(UtilityEffect::Padding(SpacingSpec::Uniform(n)));
    }
    if let Some(n) = t.strip_prefix("px-").and_then(|v| v.parse::<u16>().ok()) {
        return Ok(UtilityEffect::PaddingX(n));
    }
    if let Some(n) = t.strip_prefix("py-").and_then(|v| v.parse::<u16>().ok()) {
        return Ok(UtilityEffect::PaddingY(n));
    }
    if let Some(n) = t.strip_prefix("pt-").and_then(|v| v.parse::<u16>().ok()) {
        return Ok(UtilityEffect::PaddingTop(n));
    }
    if let Some(n) = t.strip_prefix("pr-").and_then(|v| v.parse::<u16>().ok()) {
        return Ok(UtilityEffect::PaddingRight(n));
    }
    if let Some(n) = t.strip_prefix("pb-").and_then(|v| v.parse::<u16>().ok()) {
        return Ok(UtilityEffect::PaddingBottom(n));
    }
    if let Some(n) = t.strip_prefix("pl-").and_then(|v| v.parse::<u16>().ok()) {
        return Ok(UtilityEffect::PaddingLeft(n));
    }
    if let Some(n) = t.strip_prefix("m-").and_then(|v| v.parse::<u16>().ok()) {
        return Ok(UtilityEffect::Margin(SpacingSpec::Uniform(n)));
    }
    if let Some(n) = t.strip_prefix("mx-").and_then(|v| v.parse::<u16>().ok()) {
        return Ok(UtilityEffect::MarginX(n));
    }
    if let Some(n) = t.strip_prefix("my-").and_then(|v| v.parse::<u16>().ok()) {
        return Ok(UtilityEffect::MarginY(n));
    }
    if let Some(n) = t.strip_prefix("gap-").and_then(|v| v.parse::<u16>().ok()) {
        return Ok(UtilityEffect::Gap(n));
    }
    match t {
        "bold" => Ok(UtilityEffect::Bold),
        "italic" => Ok(UtilityEffect::Italic),
        "dim" => Ok(UtilityEffect::Dim),
        "underline" => Ok(UtilityEffect::Underline),
        "reverse" => Ok(UtilityEffect::Reverse),
        "border-none" => Ok(UtilityEffect::Border(BorderStyleKind::None)),
        "border-plain" => Ok(UtilityEffect::Border(BorderStyleKind::Plain)),
        "border-rounded" => Ok(UtilityEffect::Border(BorderStyleKind::Rounded)),
        "border-double" => Ok(UtilityEffect::Border(BorderStyleKind::Double)),
        "border-thick" => Ok(UtilityEffect::Border(BorderStyleKind::Thick)),
        "w-full" => Ok(UtilityEffect::FullWidth),
        "h-full" => Ok(UtilityEffect::FullHeight),
        "truncate" => Ok(UtilityEffect::Truncate),
        "wrap" => Ok(UtilityEffect::Wrap),
        "text-left" => Ok(UtilityEffect::Align(AlignKind::Left)),
        "text-center" => Ok(UtilityEffect::Align(AlignKind::Center)),
        "text-right" => Ok(UtilityEffect::Align(AlignKind::Right)),
        _ => Err(format!(
            "unknown utility class {t:?}; supported classes include fg-<token>, bg-<token>, bold, italic, dim, underline, reverse, p-<n>, px-<n>, py-<n>, m-<n>, gap-<n>, border-rounded|double|plain|thick|none, w-full, h-full, truncate, wrap, text-left|center|right"
        )),
    }
}

/// Fully resolved concrete styling ready for Ratatui rendering.
/// Precedence: defaults < theme/variant < utility classes < explicit props.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedStyle {
    pub style: Style,
    pub border: BorderStyleKind,
    pub borders: Borders,
    pub border_style: Style,
    pub border_title: Option<String>,
    pub title_align: Alignment,
    pub padding: SpacingSpec,
    pub margin: SpacingSpec,
    pub align: Alignment,
    pub gap_override: Option<u16>,
    pub full_width: bool,
    pub full_height: bool,
    pub wrap: Option<bool>,
    pub theme: SemanticTheme,
}

impl ResolvedStyle {
    /// Resolve declarative style properties with deterministic precedence:
    /// inherited/defaults < theme/variant < utility classes < explicit properties.
    pub fn resolve(
        props: &StyleProps,
        inherited: Style,
        base_theme: ThemeName,
        support: ColorSupport,
    ) -> Result<Self, String> {
        let theme_name = props.theme.unwrap_or(base_theme);
        let theme = theme_name.palette().for_support(support);
        let mut style = inherited;
        let mut border = BorderStyleKind::None;
        let mut borders = Borders::ALL;
        let mut border_color = theme.border;
        let mut padding = SpacingSpec::default();
        let mut margin = SpacingSpec::default();
        let mut align = Alignment::Left;
        let mut gap_override = None;
        let mut full_width = false;
        let mut full_height = false;
        let mut wrap = None;

        // 1. Variant layer (above theme, below classes and explicit properties).
        if let Some(variant) = props.variant {
            match variant {
                StyleVariant::Default => {}
                StyleVariant::Primary => {
                    style = style.fg(theme.primary).add_modifier(Modifier::BOLD);
                    border_color = theme.primary;
                }
                StyleVariant::Secondary => {
                    style = style.fg(theme.secondary);
                    border_color = theme.secondary;
                }
                StyleVariant::Outline => {
                    border = BorderStyleKind::Rounded;
                    border_color = theme.border;
                }
                StyleVariant::Ghost => {
                    border = BorderStyleKind::None;
                    style = style.fg(theme.muted);
                }
                StyleVariant::Destructive => {
                    style = style.fg(theme.destructive).add_modifier(Modifier::BOLD);
                    border_color = theme.destructive;
                }
                StyleVariant::Success => {
                    style = style.fg(theme.success);
                    border_color = theme.success;
                }
                StyleVariant::Warning => {
                    style = style.fg(theme.warning);
                    border_color = theme.warning;
                }
                StyleVariant::Info => {
                    style = style.fg(theme.info);
                    border_color = theme.info;
                }
                StyleVariant::Muted => {
                    style = style.fg(theme.muted).add_modifier(Modifier::DIM);
                    border_color = theme.muted;
                }
            }
        }

        // 2. Utility class layer (left-to-right).
        let mut pad_edges = padding.edges();
        let mut pad_touched = false;
        let mut mar_edges = margin.edges();
        let mut mar_touched = false;
        for entry in &props.class {
            for token in entry.split_whitespace() {
                match parse_utility_class(token)? {
                    UtilityEffect::Fg(c) => style = style.fg(resolve_color(&c, theme, support)?),
                    UtilityEffect::Bg(c) => style = style.bg(resolve_color(&c, theme, support)?),
                    UtilityEffect::Bold => style = style.add_modifier(Modifier::BOLD),
                    UtilityEffect::Italic => style = style.add_modifier(Modifier::ITALIC),
                    UtilityEffect::Dim => style = style.add_modifier(Modifier::DIM),
                    UtilityEffect::Underline => style = style.add_modifier(Modifier::UNDERLINED),
                    UtilityEffect::Reverse => style = style.add_modifier(Modifier::REVERSED),
                    UtilityEffect::Padding(s) => {
                        pad_edges = s.edges();
                        pad_touched = true;
                    }
                    UtilityEffect::PaddingX(x) => {
                        pad_edges.1 = x;
                        pad_edges.3 = x;
                        pad_touched = true;
                    }
                    UtilityEffect::PaddingY(y) => {
                        pad_edges.0 = y;
                        pad_edges.2 = y;
                        pad_touched = true;
                    }
                    UtilityEffect::PaddingTop(t) => {
                        pad_edges.0 = t;
                        pad_touched = true;
                    }
                    UtilityEffect::PaddingRight(r) => {
                        pad_edges.1 = r;
                        pad_touched = true;
                    }
                    UtilityEffect::PaddingBottom(b) => {
                        pad_edges.2 = b;
                        pad_touched = true;
                    }
                    UtilityEffect::PaddingLeft(l) => {
                        pad_edges.3 = l;
                        pad_touched = true;
                    }
                    UtilityEffect::Margin(s) => {
                        mar_edges = s.edges();
                        mar_touched = true;
                    }
                    UtilityEffect::MarginX(x) => {
                        mar_edges.1 = x;
                        mar_edges.3 = x;
                        mar_touched = true;
                    }
                    UtilityEffect::MarginY(y) => {
                        mar_edges.0 = y;
                        mar_edges.2 = y;
                        mar_touched = true;
                    }
                    UtilityEffect::Gap(g) => gap_override = Some(g),
                    UtilityEffect::Border(b) => border = b,
                    UtilityEffect::FullWidth => full_width = true,
                    UtilityEffect::FullHeight => full_height = true,
                    UtilityEffect::Truncate => wrap = Some(false),
                    UtilityEffect::Wrap => wrap = Some(true),
                    UtilityEffect::Align(a) => align = a.into(),
                }
            }
        }
        if pad_touched {
            padding = SpacingSpec::Quad([pad_edges.0, pad_edges.1, pad_edges.2, pad_edges.3]);
        }
        if mar_touched {
            margin = SpacingSpec::Quad([mar_edges.0, mar_edges.1, mar_edges.2, mar_edges.3]);
        }

        // 3. Explicit property layer (highest precedence).
        if let Some(fg) = &props.fg {
            style = style.fg(resolve_color(fg, theme, support)?);
        }
        if let Some(bg) = &props.bg {
            style = style.bg(resolve_color(bg, theme, support)?);
        }
        apply_modifier(&mut style, Modifier::BOLD, props.bold);
        apply_modifier(&mut style, Modifier::ITALIC, props.italic);
        apply_modifier(&mut style, Modifier::DIM, props.dim);
        apply_modifier(&mut style, Modifier::UNDERLINED, props.underline);
        apply_modifier(&mut style, Modifier::REVERSED, props.reverse);
        if let Some(b) = props.border {
            border = b;
        }
        if let Some(side_spec) = &props.borders {
            borders = side_spec.to_ratatui()?;
            if border == BorderStyleKind::None && borders != Borders::NONE {
                border = BorderStyleKind::Plain;
            }
        }
        if let Some(bc) = &props.border_color {
            border_color = resolve_color(bc, theme, support)?;
        }
        if props.border_title.is_some() && border == BorderStyleKind::None {
            border = BorderStyleKind::Plain;
        }
        if let Some(p) = props.padding {
            padding = p;
        }
        if let Some(m) = props.margin {
            margin = m;
        }
        if let Some(a) = props.align {
            align = a.into();
        }

        let border_style = Style::default().fg(border_color);
        let title_align = props.title_align.map(Into::into).unwrap_or(Alignment::Left);

        Ok(Self {
            style,
            border,
            borders,
            border_style,
            border_title: props.border_title.clone(),
            title_align,
            padding,
            margin,
            align,
            gap_override,
            full_width,
            full_height,
            wrap,
            theme,
        })
    }
}

fn apply_modifier(style: &mut Style, modifier: Modifier, toggle: Option<bool>) {
    match toggle {
        Some(true) => *style = style.add_modifier(modifier),
        Some(false) => *style = style.remove_modifier(modifier),
        None => {}
    }
}

/// Return the list of supported semantic token names for documentation and schema generation.
pub fn semantic_token_names() -> BTreeSet<&'static str> {
    [
        "background",
        "foreground",
        "primary",
        "secondary",
        "accent",
        "muted",
        "border",
        "success",
        "warning",
        "destructive",
        "info",
    ]
    .into_iter()
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_semantic_tokens_and_downgrades_colors() {
        let theme = ThemeName::Nord.palette();
        let true_c = resolve_color("success", theme, ColorSupport::TrueColor).unwrap();
        assert_eq!(true_c, Color::Rgb(163, 190, 140));

        let c256 = resolve_color("success", theme, ColorSupport::Ansi256).unwrap();
        assert!(matches!(c256, Color::Indexed(_)));

        let c16 = resolve_color("success", theme, ColorSupport::Ansi16).unwrap();
        assert!(!matches!(c16, Color::Rgb(_, _, _) | Color::Indexed(_)));

        let none = resolve_color("success", theme, ColorSupport::NoColor).unwrap();
        assert_eq!(none, Color::Reset);
    }

    #[test]
    fn precedence_is_variant_then_classes_then_explicit_props() {
        let props = StyleProps {
            variant: Some(StyleVariant::Destructive),
            class: vec!["fg-success px-2 bold".into()],
            fg: Some("info".into()),
            ..Default::default()
        };
        let resolved = ResolvedStyle::resolve(
            &props,
            Style::default(),
            ThemeName::Default,
            ColorSupport::TrueColor,
        )
        .unwrap();
        // Explicit `fg: info` overrides `class: fg-success` and `variant: destructive`.
        assert_eq!(resolved.style.fg, Some(resolved.theme.info));
        assert!(resolved.style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(resolved.padding.edges(), (0, 2, 0, 2));
    }

    #[test]
    fn parses_spacing_and_partial_borders() {
        assert_eq!(SpacingSpec::parse_cli("2").unwrap().edges(), (2, 2, 2, 2));
        assert_eq!(SpacingSpec::parse_cli("1,3").unwrap().edges(), (1, 3, 1, 3));
        assert_eq!(
            SpacingSpec::parse_cli("1,2,3,4").unwrap().edges(),
            (1, 2, 3, 4)
        );
        let sides = BorderSides::List(vec!["top".into(), "bottom".into()]);
        assert_eq!(sides.to_ratatui().unwrap(), Borders::TOP | Borders::BOTTOM);
    }

    #[test]
    fn rejects_unknown_utility_class() {
        assert!(parse_utility_class("nonexistent-class").is_err());
    }
}
