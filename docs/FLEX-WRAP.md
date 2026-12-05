# Flex wrapping and aspect ratio

Horizontal containers support flex_wrap: nowrap, wrap, wrap-reverse and align_content using native Ratatui Flex. Use explicit height for multiline static output. Each line reuses the linear renderer. Aspect ratio accepts positive integer W/H or W:H in terminal cells and derives the cross-axis size when no explicit cross-axis constraint is supplied. Column wrapping, automatic wrapped viewport height and parent sizes overrides in wrapped rows remain pending.
