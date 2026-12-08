//! Deterministic motion primitives shared by future CLI and renderer adapters.

use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Supported timing curves. Inputs and outputs are normalized to [0, 1].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Easing {
    Linear,
    CubicIn,
    #[default]
    CubicOut,
    CubicInOut,
    SineInOut,
}

impl Easing {
    pub fn sample(self, progress: f64) -> f64 {
        let t = if progress.is_nan() {
            0.0
        } else {
            progress.clamp(0.0, 1.0)
        };
        match self {
            Self::Linear => t,
            Self::CubicIn => t.powi(3),
            Self::CubicOut => 1.0 - (1.0 - t).powi(3),
            Self::CubicInOut if t < 0.5 => 4.0 * t.powi(3),
            Self::CubicInOut => 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0,
            Self::SineInOut => (1.0 - (std::f64::consts::PI * t).cos()) / 2.0,
        }
    }
}

/// A timing specification independent of wall-clock time and terminal rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub duration_ms: u32,
    #[serde(default)]
    pub easing: Easing,
}

impl Timing {
    /// Reduced motion and zero duration immediately resolve to the final state.
    pub fn sample(self, elapsed: Duration, reduced_motion: bool) -> f64 {
        if reduced_motion || self.duration_ms == 0 {
            return 1.0;
        }
        self.easing
            .sample(elapsed.as_secs_f64() / (f64::from(self.duration_ms) / 1000.0))
    }

    pub fn finished(self, elapsed: Duration, reduced_motion: bool) -> bool {
        reduced_motion || elapsed >= Duration::from_millis(u64::from(self.duration_ms))
    }
}

/// Declarative entrance effects, independent of the rendering backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Effect {
    FadeIn,
    Dissolve,
    Reveal,
    SlideIn,
    Parallel,
    Sequence,
}

/// An entrance effect and its deterministic timing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnimationSpec {
    pub effect: Effect,
    pub timing: Timing,
}

/// Build a native entrance shader using the declarative timing.
pub fn native_effect(spec: AnimationSpec) -> tachyonfx::Effect {
    use tachyonfx::{fx, EffectTimer, Interpolation};
    let interpolation = match spec.timing.easing {
        Easing::Linear => Interpolation::Linear,
        Easing::CubicIn => Interpolation::CubicIn,
        Easing::CubicOut => Interpolation::CubicOut,
        Easing::CubicInOut => Interpolation::CubicInOut,
        Easing::SineInOut => Interpolation::SineInOut,
    };
    let timer = EffectTimer::from_ms(spec.timing.duration_ms, interpolation);
    match spec.effect {
        Effect::FadeIn => fx::fade_from_fg(ratatui::style::Color::Black, timer),
        Effect::Dissolve => fx::coalesce(timer),
        Effect::Reveal => fx::sweep_in(
            tachyonfx::Motion::UpToDown,
            4,
            0,
            ratatui::style::Color::Black,
            timer,
        ),
        Effect::SlideIn => fx::slide_in(
            tachyonfx::Motion::LeftToRight,
            8,
            0,
            ratatui::style::Color::Black,
            timer,
        ),
        Effect::Parallel => fx::parallel(&[
            fx::coalesce(timer),
            fx::fade_from_fg(ratatui::style::Color::Black, timer),
        ]),
        Effect::Sequence => {
            let first = EffectTimer::from_ms(spec.timing.duration_ms / 2, interpolation);
            let second = EffectTimer::from_ms(
                spec.timing.duration_ms - spec.timing.duration_ms / 2,
                interpolation,
            );
            fx::sequence(&[
                fx::coalesce(first),
                fx::fade_from_fg(ratatui::style::Color::Black, second),
            ])
        }
    }
}

/// Reveal a buffer from top to bottom, preserving complete rows and wide glyphs.
pub fn reveal(buffer: &mut ratatui::buffer::Buffer, progress: f64) {
    let area = *buffer.area();
    let visible = (f64::from(area.height) * Easing::Linear.sample(progress)).floor() as u16;
    for y in area.top().saturating_add(visible)..area.bottom() {
        for x in area.left()..area.right() {
            buffer[(x, y)].reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveal_preserves_complete_rows() {
        let mut buffer = ratatui::buffer::Buffer::with_lines(["abc", "def"]);
        reveal(&mut buffer, 0.5);
        assert_eq!(buffer[(0, 0)].symbol(), "a");
        assert_eq!(buffer[(0, 1)].symbol(), " ");
    }

    #[test]
    fn curves_have_exact_endpoints() {
        for curve in [
            Easing::Linear,
            Easing::CubicIn,
            Easing::CubicOut,
            Easing::CubicInOut,
            Easing::SineInOut,
        ] {
            assert_eq!(curve.sample(-1.0), 0.0);
            assert_eq!(curve.sample(2.0), 1.0);
            assert_eq!(curve.sample(f64::NAN), 0.0);
        }
    }

    #[test]
    fn deterministic_timing_and_reduced_motion() {
        let timing = Timing {
            duration_ms: 400,
            easing: Easing::Linear,
        };
        assert_eq!(timing.sample(Duration::from_millis(100), false), 0.25);
        assert!(!timing.finished(Duration::from_millis(100), false));
        assert_eq!(timing.sample(Duration::ZERO, true), 1.0);
        assert!(timing.finished(Duration::ZERO, true));
        assert_eq!(timing.sample(Duration::from_secs(1), false), 1.0);
    }

    #[test]
    fn animation_spec_roundtrip() {
        let spec: AnimationSpec =
            serde_json::from_str(r#"{"effect":"fade-in","timing":{"duration_ms":300}}"#).unwrap();
        assert_eq!(spec.effect, Effect::FadeIn);
        assert_eq!(spec.timing.easing, Easing::CubicOut);
        let yaml = serde_yaml_ng::to_string(&spec).unwrap();
        assert_eq!(
            serde_yaml_ng::from_str::<AnimationSpec>(&yaml).unwrap(),
            spec
        );
        assert!(serde_json::from_str::<AnimationSpec>(
            r#"{"effect":"unknown","timing":{"duration_ms":300}}"#
        )
        .is_err());
    }

    #[test]
    fn timing_json_contract() {
        let timing: Timing = serde_json::from_str(r#"{"duration_ms":300}"#).unwrap();
        assert_eq!(timing.easing, Easing::CubicOut);
        assert!(serde_json::from_str::<Timing>(r#"{"duration_ms":-1}"#).is_err());
    }
}
