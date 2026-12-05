# Weighted flex sizing

Linear containers opt in when a visible child specifies flex_grow, flex_shrink or flex_basis. Basis accepts the shared constraint syntax. Growth defaults to native Fill weight or zero; shrink defaults to one and is weighted by initial size. Min/max bound redistribution. Native Ratatui Layout places resulting lengths and handles infeasible constraints; exact CSS rounding and overflow behavior are not promised. Aspect ratio and wrapping remain pending.
