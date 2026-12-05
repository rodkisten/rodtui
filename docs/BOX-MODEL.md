# Cross-axis alignment and grid gaps

`align_items` and `align_self` accept `stretch`, `start`, `center`, `end`. Child overrides parent. Native Ratatui Flex positions the constrained rectangle. Row children use intrinsic height when no explicit height exists; column children need an explicit width or maximum width to shrink. Stretch preserves legacy behavior. Grid `row_gap` and `column_gap` override `gap` independently. CLI flags use kebab-case. Aspect ratio and intrinsic width measurement remain future work.
