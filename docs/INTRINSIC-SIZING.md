# Intrinsic sizing

Explicit `auto` on the main axis of a linear container measures content rather than mapping to Fill. Cross-axis non-stretch alignment uses natural width for text, rows, columns and stacks. Ratatui Text::width measures display cells. Unsupported widgets retain available width; dynamic text and grid intrinsic width are not yet measured. Existing omitted main-axis constraints retain their previous behavior.
