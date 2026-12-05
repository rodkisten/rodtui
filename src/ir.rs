//! Unified intermediate representation (IR) for declarative RodTUI interfaces.
//!
//! CLI flags, NDJSON streams, YAML/JSON files, and Rust API callers all normalize
//! into [`ComponentSpec`] and [`AppDocument`]. Keeping one shared model prevents
//! schema drift and ensures validation and diagnostics work uniformly across
//! every surface.

use std::{collections::BTreeMap, fmt, str::FromStr};

use ratatui::layout::{Constraint, Direction, Flex};
use serde::{de, Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::style::{AlignKind, SpacingSpec, StyleProps, ThemeName};

pub const IR_VERSION: u32 = 1;
const MAX_TREE_DEPTH: usize = 64;

fn default_version() -> u32 {
    IR_VERSION
}

fn is_default_version(v: &u32) -> bool {
    *v == IR_VERSION
}

/// Declarative constraint supporting integers, percentages, flex weights, ratios,
/// `min(...)`, `max(...)`, `auto`, `clamp(min, preferred, max)`, and legacy object maps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SizeConstraint {
    Fixed(u16),
    Percent(u16),
    Fill(u16),
    Min(u16),
    Max(u16),
    Ratio(u32, u32),
    Auto,
    Clamp {
        min: u16,
        preferred: Box<SizeConstraint>,
        max: u16,
    },
}

impl SizeConstraint {
    /// Parse a human-friendly constraint string such as `20`, `30%`, `1fr`, `2/3`,
    /// `min(10)`, `max(40)`, `auto`, or `clamp(10, 30%, 60)`.
    pub fn parse_str(raw: &str) -> Result<Self, String> {
        let s = raw.trim();
        if s.eq_ignore_ascii_case("auto") {
            return Ok(Self::Auto);
        }
        if let Some(inner) = s.strip_prefix("min(").and_then(|v| v.strip_suffix(')')) {
            let n = inner
                .trim()
                .parse::<u16>()
                .map_err(|_| format!("invalid min() constraint {raw:?}"))?;
            return Ok(Self::Min(n));
        }
        if let Some(inner) = s.strip_prefix("max(").and_then(|v| v.strip_suffix(')')) {
            let n = inner
                .trim()
                .parse::<u16>()
                .map_err(|_| format!("invalid max() constraint {raw:?}"))?;
            return Ok(Self::Max(n));
        }
        if let Some(inner) = s.strip_prefix("clamp(").and_then(|v| v.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').collect();
            if parts.len() != 3 {
                return Err(format!(
                    "clamp() expects 3 arguments (min, preferred, max), got {raw:?}"
                ));
            }
            let min = parts[0]
                .trim()
                .parse::<u16>()
                .map_err(|_| format!("invalid clamp() min in {raw:?}"))?;
            let preferred = Self::parse_str(parts[1])?;
            let max = parts[2]
                .trim()
                .parse::<u16>()
                .map_err(|_| format!("invalid clamp() max in {raw:?}"))?;
            if min > max {
                return Err(format!(
                    "clamp() min ({min}) exceeds max ({max}) in {raw:?}"
                ));
            }
            return Ok(Self::Clamp {
                min,
                preferred: Box::new(preferred),
                max,
            });
        }
        if let Some(pct) = s.strip_suffix('%') {
            let n = pct
                .trim()
                .parse::<u16>()
                .map_err(|_| format!("invalid percentage constraint {raw:?}"))?;
            if n > 100 {
                return Err(format!("percentage constraint must be <= 100, got {raw:?}"));
            }
            return Ok(Self::Percent(n));
        }
        if let Some(fr) = s.strip_suffix("fr") {
            let n = if fr.trim().is_empty() {
                1
            } else {
                fr.trim()
                    .parse::<u16>()
                    .map_err(|_| format!("invalid flex constraint {raw:?}"))?
            };
            if n == 0 {
                return Err(format!("flex weight must be >= 1, got {raw:?}"));
            }
            return Ok(Self::Fill(n));
        }
        if let Some(star) = s.strip_suffix('*') {
            let n = if star.trim().is_empty() {
                1
            } else {
                star.trim()
                    .parse::<u16>()
                    .map_err(|_| format!("invalid fill constraint {raw:?}"))?
            };
            if n == 0 {
                return Err(format!("fill weight must be >= 1, got {raw:?}"));
            }
            return Ok(Self::Fill(n));
        }
        if let Some((num, den)) = s.split_once('/') {
            let n = num
                .trim()
                .parse::<u32>()
                .map_err(|_| format!("invalid ratio numerator in {raw:?}"))?;
            let d = den
                .trim()
                .parse::<u32>()
                .map_err(|_| format!("invalid ratio denominator in {raw:?}"))?;
            if d == 0 {
                return Err(format!("ratio denominator must be > 0 in {raw:?}"));
            }
            return Ok(Self::Ratio(n, d));
        }
        if let Ok(n) = s.parse::<u16>() {
            return Ok(Self::Fixed(n));
        }
        Err(format!(
            "invalid size constraint {raw:?}; expected N, N%, Nfr, min(N), max(N), N/M, auto, or clamp(min,pref,max)"
        ))
    }

    /// Resolve against an available parent dimension (for `clamp()` and `auto`) into Ratatui `Constraint`.
    pub fn to_ratatui(&self, available: u16) -> Constraint {
        match self {
            Self::Fixed(n) => Constraint::Length(*n),
            Self::Percent(n) => Constraint::Percentage(*n),
            Self::Fill(n) => Constraint::Fill(*n),
            Self::Min(n) => Constraint::Min(*n),
            Self::Max(n) => Constraint::Max(*n),
            Self::Ratio(n, d) => Constraint::Ratio(*n, *d),
            Self::Auto => Constraint::Fill(1),
            Self::Clamp {
                min,
                preferred,
                max,
            } => {
                let target = match preferred.as_ref() {
                    Self::Fixed(n) => *n,
                    Self::Percent(p) => ((u32::from(available) * u32::from(*p)) / 100) as u16,
                    Self::Ratio(n, d) if *d > 0 => {
                        ((u32::from(available) * *n) / *d).min(u32::from(u16::MAX)) as u16
                    }
                    Self::Min(n) => (*n).max(available),
                    Self::Max(n) => (*n).min(available),
                    _ => available,
                };
                Constraint::Length(target.clamp(*min, *max))
            }
        }
    }

    /// Canonical compact string representation used by `--emit` and serialization.
    pub fn canonical_string(&self) -> String {
        match self {
            Self::Fixed(n) => n.to_string(),
            Self::Percent(n) => format!("{n}%"),
            Self::Fill(n) => format!("{n}fr"),
            Self::Min(n) => format!("min({n})"),
            Self::Max(n) => format!("max({n})"),
            Self::Ratio(n, d) => format!("{n}/{d}"),
            Self::Auto => "auto".into(),
            Self::Clamp {
                min,
                preferred,
                max,
            } => format!("clamp({min},{},{max})", preferred.canonical_string()),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::Percent(n) if *n > 100 => Err("percentage constraint must be <= 100".into()),
            Self::Fill(0) => Err("flex constraint must be >= 1".into()),
            Self::Ratio(_, 0) => Err("ratio denominator must be > 0".into()),
            Self::Clamp {
                min,
                preferred,
                max,
            } => {
                if min > max {
                    return Err(format!("clamp min ({min}) exceeds max ({max})"));
                }
                preferred.validate()
            }
            _ => Ok(()),
        }
    }
}

impl FromStr for SizeConstraint {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse_str(s)
    }
}

impl fmt::Display for SizeConstraint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.canonical_string())
    }
}

impl Serialize for SizeConstraint {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Fixed(n) => serializer.serialize_u16(*n),
            _ => serializer.serialize_str(&self.canonical_string()),
        }
    }
}

impl<'de> Deserialize<'de> for SizeConstraint {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum RawConstraint {
            Num(u16),
            Text(String),
            LegacyFixed { fixed: u16 },
            LegacyPercent { percent: u16 },
            LegacyMin { min: u16 },
            LegacyMax { max: u16 },
            LegacyFill { fill: u16 },
        }

        match RawConstraint::deserialize(deserializer)? {
            RawConstraint::Num(n) => Ok(Self::Fixed(n)),
            RawConstraint::Text(s) => Self::parse_str(&s).map_err(de::Error::custom),
            RawConstraint::LegacyFixed { fixed } => Ok(Self::Fixed(fixed)),
            RawConstraint::LegacyPercent { percent } => {
                if percent > 100 {
                    return Err(de::Error::custom("percent must be <= 100"));
                }
                Ok(Self::Percent(percent))
            }
            RawConstraint::LegacyMin { min } => Ok(Self::Min(min)),
            RawConstraint::LegacyMax { max } => Ok(Self::Max(max)),
            RawConstraint::LegacyFill { fill } => {
                if fill == 0 {
                    return Err(de::Error::custom("fill must be >= 1"));
                }
                Ok(Self::Fill(fill))
            }
        }
    }
}

/// Layout container direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LayoutDirection {
    #[serde(alias = "horizontal")]
    Row,
    #[serde(alias = "vertical")]
    Column,
}

impl FromStr for LayoutDirection {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "row" | "horizontal" => Ok(Self::Row),
            "column" | "vertical" => Ok(Self::Column),
            _ => Err(format!(
                "unknown direction {s:?}; expected row, column, horizontal, or vertical"
            )),
        }
    }
}

impl From<LayoutDirection> for Direction {
    fn from(value: LayoutDirection) -> Self {
        match value {
            LayoutDirection::Row => Self::Horizontal,
            LayoutDirection::Column => Self::Vertical,
        }
    }
}

/// Flex distribution along the main axis mapped to Ratatui's [`Flex`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum JustifyKind {
    Legacy,
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

impl From<JustifyKind> for Flex {
    fn from(value: JustifyKind) -> Self {
        match value {
            JustifyKind::Legacy => Self::Legacy,
            JustifyKind::Start => Self::Start,
            JustifyKind::Center => Self::Center,
            JustifyKind::End => Self::End,
            JustifyKind::SpaceBetween => Self::SpaceBetween,
            JustifyKind::SpaceAround => Self::SpaceAround,
            JustifyKind::SpaceEvenly => Self::SpaceEvenly,
        }
    }
}

/// Overflow handling behavior inside constrained terminal boxes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OverflowMode {
    #[default]
    Clip,
    Wrap,
    Scroll,
    Ellipsis,
}

/// Conditional visibility literal or state expression (`$state.foo`, `$computed.bar`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum VisibilitySpec {
    Literal(bool),
    Expression(String),
}

/// Cross-axis placement; stretch preserves the original allocated rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CrossAlign {
    Stretch,
    Start,
    Center,
    End,
}

/// Shared layout properties present on every [`ComponentSpec`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutProps {
    /// Width-to-height ratio in terminal cells.
    #[serde(
        default,
        alias = "aspect-ratio",
        skip_serializing_if = "Option::is_none"
    )]
    pub aspect_ratio: Option<String>,
    #[serde(default, alias = "flex-wrap", skip_serializing_if = "Option::is_none")]
    pub flex_wrap: Option<FlexWrap>,
    #[serde(
        default,
        alias = "align-content",
        skip_serializing_if = "Option::is_none"
    )]
    pub align_content: Option<JustifyKind>,
    #[serde(default, alias = "flex-grow", skip_serializing_if = "Option::is_none")]
    pub flex_grow: Option<u16>,
    #[serde(
        default,
        alias = "flex-shrink",
        skip_serializing_if = "Option::is_none"
    )]
    pub flex_shrink: Option<u16>,
    #[serde(default, alias = "flex-basis", skip_serializing_if = "Option::is_none")]
    pub flex_basis: Option<SizeConstraint>,
    /// Independent grid track spacing, falling back to the common gap.
    #[serde(default, alias = "row-gap", skip_serializing_if = "Option::is_none")]
    pub row_gap: Option<u16>,
    #[serde(default, alias = "column-gap", skip_serializing_if = "Option::is_none")]
    pub column_gap: Option<u16>,
    /// Cross-axis distribution for linear containers.
    #[serde(
        default,
        alias = "align-items",
        skip_serializing_if = "Option::is_none"
    )]
    pub align_items: Option<CrossAlign>,
    #[serde(default, alias = "align-self", skip_serializing_if = "Option::is_none")]
    pub align_self: Option<CrossAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<SizeConstraint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<SizeConstraint>,
    #[serde(default, alias = "min-width", skip_serializing_if = "Option::is_none")]
    pub min_width: Option<u16>,
    #[serde(default, alias = "min-height", skip_serializing_if = "Option::is_none")]
    pub min_height: Option<u16>,
    #[serde(default, alias = "max-width", skip_serializing_if = "Option::is_none")]
    pub max_width: Option<u16>,
    #[serde(default, alias = "max-height", skip_serializing_if = "Option::is_none")]
    pub max_height: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding: Option<SpacingSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin: Option<SpacingSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<AlignKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub justify: Option<JustifyKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<LayoutDirection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overflow: Option<OverflowMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<VisibilitySpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<u16>,
    /// Minimum responsive track width in terminal cells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_column_width: Option<u16>,
    /// Row track sizing; omitted preserves equal flexible rows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_rows: Option<SizeConstraint>,
    #[serde(
        default,
        alias = "template-columns",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub template_columns: Vec<SizeConstraint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sizes: Vec<SizeConstraint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FlexWrap {
    Nowrap,
    Wrap,
    WrapReverse,
}

/// Parse a positive integer ratio without floating-point ambiguity.
pub fn parse_aspect_ratio(value: &str) -> Option<(u16, u16)> {
    let (w, h) = value.split_once('/').or_else(|| value.split_once(':'))?;
    let w: u16 = w.trim().parse().ok()?;
    let h: u16 = h.trim().parse().ok()?;
    (w > 0 && h > 0).then_some((w, h))
}

impl LayoutProps {
    pub fn is_empty(&self) -> bool {
        self == &Self::default()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self
            .aspect_ratio
            .as_deref()
            .is_some_and(|value| parse_aspect_ratio(value).is_none())
        {
            return Err("aspect_ratio must be a positive W/H ratio, for example 2/1".into());
        }
        if let Some(w) = &self.width {
            w.validate()?;
        }
        if let Some(h) = &self.height {
            h.validate()?;
        }
        if let (Some(min), Some(max)) = (self.min_width, self.max_width) {
            if min > max {
                return Err(format!("min_width ({min}) exceeds max_width ({max})"));
            }
        }
        if let (Some(min), Some(max)) = (self.min_height, self.max_height) {
            if min > max {
                return Err(format!("min_height ({min}) exceeds max_height ({max})"));
            }
        }
        if matches!(self.columns, Some(0)) {
            return Err("grid columns must be >= 1".into());
        }
        if self.min_column_width == Some(0) {
            return Err("min_column_width must be >= 1".into());
        }
        if let Some(rows) = &self.auto_rows {
            rows.validate()?;
        }
        for c in &self.template_columns {
            c.validate()?;
        }
        for s in &self.sizes {
            s.validate()?;
        }
        Ok(())
    }
}

/// Declarative state binding metadata for a component.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateProps {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial: Option<Value>,
}

impl StateProps {
    pub fn is_empty(&self) -> bool {
        self.bind.is_none() && self.initial.is_none()
    }
}

/// Declarative actions dispatched by keybindings or component events.
/// Uses explicit internally tagged representation so YAML never needs `!Tags`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ActionSpec {
    Set {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<Value>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        values: BTreeMap<String, Value>,
    },
    /// Evaluate a condition and execute only the matching ordered action list.
    When {
        left: Value,
        equals: Value,
        then: Vec<ActionSpec>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        otherwise: Vec<ActionSpec>,
    },
    Toggle {
        key: String,
    },
    Show {
        key: String,
    },
    Hide {
        key: String,
    },
    Emit {
        event: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<String>,
        #[serde(default, skip_serializing_if = "Value::is_null")]
        payload: Value,
    },
    Focus {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        direction: Option<String>,
    },
    Reload {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<String>,
    },
    Select {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<usize>,
    },
    Deselect {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<usize>,
    },
    #[serde(alias = "select_all")]
    SelectAll {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
    },
    #[serde(alias = "deselect_all")]
    DeselectAll {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
    },
    #[serde(alias = "toggle_all")]
    ToggleAll {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
    },
    Accept,
    Cancel,
    Exit {
        #[serde(default)]
        code: i32,
    },
    #[serde(alias = "toggle_preview")]
    TogglePreview,
    Scroll {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<String>,
        #[serde(default)]
        delta: i32,
    },
    Modal {
        title: String,
        text: String,
    },
    Message {
        text: String,
    },
}

/// Keybinding entry mapping a normalized key chord to ordered actions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyBindingSpec {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub actions: Vec<ActionSpec>,
}

/// Event subscription binding triggered by runtime events (`widget.*`, `command.*`, etc.).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventBindingSpec {
    pub on: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    pub actions: Vec<ActionSpec>,
}

/// Structured preview provider specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum PreviewSpec {
    Text {
        content: String,
    },
    File {
        path: String,
    },
    Json {
        value: Value,
    },
    Command {
        program: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        timeout_ms: Option<u64>,
    },
}

/// Supported format for declarative data sources.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SourceFormat {
    #[default]
    Text,
    Lines,
    Json,
    Ndjson,
    Yaml,
    Csv,
}

/// Declarative data source definition shared across components and `AppDocument`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum DataSourceSpec {
    Static {
        data: Value,
        #[serde(default)]
        query: Option<String>,
    },
    Stdin {
        #[serde(default)]
        format: SourceFormat,
        #[serde(default)]
        query: Option<String>,
    },
    File {
        path: String,
        #[serde(default)]
        format: SourceFormat,
        #[serde(default)]
        query: Option<String>,
    },
    Command {
        program: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        format: SourceFormat,
        #[serde(default)]
        query: Option<String>,
        #[serde(default)]
        timeout_ms: Option<u64>,
    },
    State {
        path: String,
        #[serde(default)]
        query: Option<String>,
    },
}

/// Unified declarative component node shared by CLI `--emit`, NDJSON composition,
/// YAML/JSON documents, and the Rust API.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentSpec {
    #[serde(
        default = "default_version",
        skip_serializing_if = "is_default_version"
    )]
    pub version: u32,
    #[serde(rename = "type", alias = "component")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<crate::motion::AnimationSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub props: Map<String, Value>,
    #[serde(default, skip_serializing_if = "LayoutProps::is_empty")]
    pub layout: LayoutProps,
    #[serde(default, skip_serializing_if = "StyleProps::is_empty")]
    pub style: StyleProps,
    #[serde(default, skip_serializing_if = "StateProps::is_empty")]
    pub state: StateProps,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub events: BTreeMap<String, Vec<ActionSpec>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub slots: BTreeMap<String, Box<ComponentSpec>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<ComponentSpec>,
}

impl ComponentSpec {
    /// Construct a new component node with canonical defaults.
    pub fn new(kind: impl Into<String>) -> Self {
        Self {
            version: IR_VERSION,
            kind: kind.into(),
            animation: None,
            id: None,
            key: None,
            props: Map::new(),
            layout: LayoutProps::default(),
            style: StyleProps::default(),
            state: StateProps::default(),
            events: BTreeMap::new(),
            slots: BTreeMap::new(),
            children: Vec::new(),
        }
    }

    pub fn with_id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn with_key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn with_prop(mut self, name: impl Into<String>, value: Value) -> Self {
        self.props.insert(name.into(), value);
        self
    }

    pub fn with_child(mut self, child: ComponentSpec) -> Self {
        self.children.push(child);
        self
    }

    pub fn with_children(mut self, children: Vec<ComponentSpec>) -> Self {
        self.children = children;
        self
    }

    /// Normalize component aliases and propagate shared padding/layout defaults.
    pub fn normalize(&mut self) {
        self.kind = normalize_component_kind(&self.kind).to_owned();
        if self.style.padding.is_none() {
            if let Some(padding) = self.layout.padding {
                self.style.padding = Some(padding);
            }
        }
        if self.layout.padding.is_none() {
            if let Some(padding) = self.style.padding {
                self.layout.padding = Some(padding);
            }
        }
        for slot in self.slots.values_mut() {
            slot.normalize();
        }
        for child in &mut self.children {
            child.normalize();
        }
    }

    /// Validate the component tree recursively, reporting exact component paths on failure.
    pub fn validate(&self) -> Result<(), String> {
        let mut ids = BTreeMap::new();
        self.validate_at("root", 0, &mut ids)
    }

    fn validate_at(
        &self,
        path: &str,
        depth: usize,
        ids: &mut BTreeMap<String, String>,
    ) -> Result<(), String> {
        if self.version != IR_VERSION {
            return Err(format!(
                "{path}: unsupported component version {}; expected {IR_VERSION}",
                self.version
            ));
        }
        if depth > MAX_TREE_DEPTH {
            return Err(format!(
                "{path}: component tree depth exceeds maximum of {MAX_TREE_DEPTH}"
            ));
        }
        let canonical = normalize_component_kind(&self.kind);
        if !is_known_component_kind(canonical) {
            let suggestion = suggest_component_kind(&self.kind)
                .map(|s| format!(" (did you mean {s:?}?)"))
                .unwrap_or_default();
            return Err(format!(
                "{path}: unknown component type {:?}{suggestion}",
                self.kind
            ));
        }
        if let Some(id) = &self.id {
            if id.trim().is_empty() {
                return Err(format!("{path}: component id must not be empty"));
            }
            if let Some(prev) = ids.insert(id.clone(), path.to_owned()) {
                return Err(format!(
                    "{path}: duplicate component id {id:?} (already defined at {prev})"
                ));
            }
        }
        self.layout
            .validate()
            .map_err(|err| format!("{path}.layout: {err}"))?;
        self.style
            .validate()
            .map_err(|err| format!("{path}.style: {err}"))?;

        validate_component_props(canonical, &self.props, path)?;

        for (slot_name, slot_child) in &self.slots {
            if !matches!(
                slot_name.as_str(),
                "header" | "footer" | "item" | "empty" | "preview"
            ) {
                return Err(format!(
                    "{path}.slots.{slot_name}: unknown slot name; expected header, footer, item, empty, or preview"
                ));
            }
            slot_child.validate_at(&format!("{path}.slots.{slot_name}"), depth + 1, ids)?;
        }
        for (idx, child) in self.children.iter().enumerate() {
            child.validate_at(&format!("{path}.children[{idx}]"), depth + 1, ids)?;
        }
        Ok(())
    }

    /// Serialize to compact single-line JSON for `--emit` / NDJSON pipelines.
    pub fn to_ndjson_line(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|e| e.to_string())
    }
}

/// Complete declarative application document combining state, computed expressions,
/// data sources, keybindings, event handlers, and a root [`ComponentSpec`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppDocument {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<ThemeName>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub state: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub computed: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sources: BTreeMap<String, DataSourceSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bindings: Vec<KeyBindingSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<EventBindingSpec>,
    #[serde(alias = "layout")]
    pub root: ComponentSpec,
}

impl AppDocument {
    pub fn from_component(root: ComponentSpec) -> Self {
        Self {
            version: IR_VERSION,
            theme: None,
            state: BTreeMap::new(),
            computed: BTreeMap::new(),
            sources: BTreeMap::new(),
            bindings: Vec::new(),
            events: Vec::new(),
            root,
        }
    }

    pub fn normalize_and_validate(&mut self) -> Result<(), String> {
        if self.version != IR_VERSION {
            return Err(format!(
                "unsupported document version {}; expected {IR_VERSION}",
                self.version
            ));
        }
        self.root.normalize();
        self.root.validate()?;
        Ok(())
    }
}

/// Canonicalize legacy or alias component names into unified IR component types.
pub fn normalize_component_kind(kind: &str) -> &str {
    match kind.trim().to_ascii_lowercase().as_str() {
        "paragraph" | "text" => "text",
        "panel" | "block" => "block",
        "divider" | "separator" => "separator",
        "progress" | "gauge" => "gauge",
        "line-gauge" | "line_gauge" | "linegauge" => "line_gauge",
        "bar-chart" | "bar_chart" | "barchart" => "bar_chart",
        "multi-select" | "multi_select" | "multiselect" => "multi_select",
        "command-palette" | "command_palette" | "commandpalette" => "command_palette",
        "status-bar" | "status_bar" | "statusbar" => "statusbar",
        "key-bindings" | "key_bindings" | "keybindings" => "keybindings",
        "textarea" | "text-area" | "text_area" => "textarea",
        "row" => "row",
        "column" => "column",
        "center" => "center",
        "grid" => "grid",
        "stack" => "stack",
        "split" => "split",
        "spacer" => "spacer",
        "list" => "list",
        "table" => "table",
        "tabs" => "tabs",
        "scrollbar" => "scrollbar",
        "clear" => "clear",
        "sparkline" => "sparkline",
        "chart" => "chart",
        "calendar" => "calendar",
        "canvas" => "canvas",
        "fill" => "fill",
        "select" => "select",
        "choose" => "choose",
        "confirm" => "confirm",
        "input" => "input",
        "checkbox" => "checkbox",
        "radio" => "radio",
        "spinner" => "spinner",
        "alert" => "alert",
        "badge" => "badge",
        "status" => "status",
        "button" => "button",
        "dialog" => "dialog",
        "details" => "details",
        "view" => "view",
        "menu" => "menu",
        _ => kind.trim(),
    }
}

/// Return all canonical component types registered in the declarative IR.
pub fn known_component_kinds() -> &'static [&'static str] {
    &[
        "row",
        "column",
        "block",
        "center",
        "grid",
        "stack",
        "split",
        "spacer",
        "separator",
        "text",
        "list",
        "table",
        "tabs",
        "gauge",
        "line_gauge",
        "scrollbar",
        "clear",
        "sparkline",
        "bar_chart",
        "chart",
        "calendar",
        "canvas",
        "fill",
        "select",
        "multi_select",
        "choose",
        "confirm",
        "input",
        "textarea",
        "checkbox",
        "radio",
        "spinner",
        "alert",
        "badge",
        "status",
        "statusbar",
        "keybindings",
        "command_palette",
        "button",
        "dialog",
        "details",
        "view",
        "menu",
    ]
}

pub fn is_known_component_kind(kind: &str) -> bool {
    known_component_kinds().contains(&kind)
}

fn suggest_component_kind(input: &str) -> Option<&'static str> {
    let input_lower = input.to_ascii_lowercase();
    let mut best: Option<(usize, &'static str)> = None;
    for &candidate in known_component_kinds() {
        let d = edit_distance(&input_lower, candidate);
        if d <= 2 && best.is_none_or(|(best_d, _)| d < best_d) {
            best = Some((d, candidate));
        }
    }
    best.map(|(_, c)| c)
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ch) in a.chars().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, other) in b.iter().enumerate() {
            let old = row[j + 1];
            row[j + 1] = (old + 1)
                .min(row[j] + 1)
                .min(diag + usize::from(ch != *other));
            diag = old;
        }
    }
    row[b.len()]
}

fn validate_component_props(
    kind: &str,
    props: &Map<String, Value>,
    path: &str,
) -> Result<(), String> {
    match kind {
        "gauge" | "line_gauge" => {
            let val = props.get("value").or_else(|| props.get("percent"));
            if let Some(v) = val {
                if let Some(n) = v.as_f64() {
                    if !(0.0..=100.0).contains(&n) {
                        return Err(format!(
                            "{path}.props.value: gauge value must be between 0 and 100, got {n}"
                        ));
                    }
                } else if !v.as_str().is_some_and(|s| s.starts_with('$')) {
                    return Err(format!(
                        "{path}.props.value: expected number 0..=100 or $state reference"
                    ));
                }
            }
        }
        "table" => {
            if let (Some(headers), Some(rows)) = (
                props.get("headers").and_then(Value::as_array),
                props.get("rows").and_then(Value::as_array),
            ) {
                for (r_idx, row) in rows.iter().enumerate() {
                    if let Some(cells) = row.as_array() {
                        if !headers.is_empty() && cells.len() != headers.len() {
                            return Err(format!(
                                "{path}.props.rows[{r_idx}]: expected {} columns to match headers, got {}",
                                headers.len(),
                                cells.len()
                            ));
                        }
                    }
                }
            }
        }
        "tabs" => {
            if let (Some(titles), Some(selected)) = (
                props.get("titles").and_then(Value::as_array),
                props.get("selected").and_then(Value::as_u64),
            ) {
                if !titles.is_empty() && (selected as usize) >= titles.len() {
                    return Err(format!(
                        "{path}.props.selected: index {selected} out of range for {} tabs",
                        titles.len()
                    ));
                }
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::BorderStyleKind;

    #[test]
    fn parses_all_size_constraints_including_legacy_objects() {
        assert_eq!(
            SizeConstraint::parse_str("20").unwrap(),
            SizeConstraint::Fixed(20)
        );
        assert_eq!(
            SizeConstraint::parse_str("30%").unwrap(),
            SizeConstraint::Percent(30)
        );
        assert_eq!(
            SizeConstraint::parse_str("2fr").unwrap(),
            SizeConstraint::Fill(2)
        );
        assert_eq!(
            SizeConstraint::parse_str("min(10)").unwrap(),
            SizeConstraint::Min(10)
        );
        assert_eq!(
            SizeConstraint::parse_str("max(40)").unwrap(),
            SizeConstraint::Max(40)
        );
        assert_eq!(
            SizeConstraint::parse_str("2/3").unwrap(),
            SizeConstraint::Ratio(2, 3)
        );
        assert_eq!(
            SizeConstraint::parse_str("auto").unwrap(),
            SizeConstraint::Auto
        );
        let clamp = SizeConstraint::parse_str("clamp(10, 50%, 40)").unwrap();
        assert_eq!(clamp.to_ratatui(100), Constraint::Length(40));
        assert_eq!(clamp.to_ratatui(50), Constraint::Length(25));
        assert_eq!(clamp.to_ratatui(10), Constraint::Length(10));

        let legacy: SizeConstraint = serde_json::from_str(r#"{"percent":45}"#).unwrap();
        assert_eq!(legacy, SizeConstraint::Percent(45));
    }

    #[test]
    fn yaml_and_json_roundtrip_without_tags() {
        let yaml = r#"
type: select
id: projects
key: project-picker
props:
  multi: true
  search: fuzzy
  cycle: true
layout:
  width: 1fr
  min-height: 5
style:
  border: rounded
  padding: [1, 2]
state:
  bind: selectedProjects
events:
  select:
    - type: emit
      event: project.selected
slots: {}
children: []
"#;
        let mut spec: ComponentSpec = serde_yaml_ng::from_str(yaml).unwrap();
        spec.normalize();
        spec.validate().unwrap();
        assert_eq!(spec.kind, "select");
        assert_eq!(spec.layout.width, Some(SizeConstraint::Fill(1)));
        assert_eq!(spec.layout.min_height, Some(5));
        assert_eq!(spec.style.border, Some(BorderStyleKind::Rounded));
        assert_eq!(spec.style.padding, Some(SpacingSpec::Pair([1, 2])));

        let line = spec.to_ndjson_line().unwrap();
        assert!(!line.contains('\n'));
        let reparsed: ComponentSpec = serde_json::from_str(&line).unwrap();
        assert_eq!(reparsed, spec);
    }

    #[test]
    fn reports_path_and_suggestion_on_invalid_component() {
        let mut root = ComponentSpec::new("column").with_child(ComponentSpec::new("gaugee"));
        root.normalize();
        let err = root.validate().unwrap_err();
        assert!(err.contains("root.children[0]"));
        assert!(err.contains("did you mean \"gauge\""));
    }
}
