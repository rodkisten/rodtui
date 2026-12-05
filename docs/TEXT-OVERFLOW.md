# Text overflow and intrinsic measurement

The declarative renderer shares the wrap policy between intrinsic height and Ratatui Paragraph rendering. Explicit clip and ellipsis override wrap. Ellipsis is applied separately to each logical line. Row counts saturate at u16::MAX rather than wrapping on conversion.

## Verification

Run `cargo test text_measurement_respects_overflow_and_saturates` and `cargo clippy --all-targets -- -D warnings`.

CLI smoke test: `rodtui text "🦀 Rodtui · 日本語" --width 12 --wrap --static`.

## Remaining limitations

Wrapped height is a display-cell estimate, not exact Ratatui word-wrap measurement. Grapheme-aware ellipsis, cross-axis alignment and flex basis/shrink remain follow-up work. No new public flags or schema fields are introduced in this change.
