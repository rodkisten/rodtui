# Multiple diagnostics

`rodtui validate menu --all` collects independent blank-label errors in document order. JSON and YAML render arrays; pretty and plain render each error and a total. Parsing remains fail-fast. Other validation kinds reject --all. Complex fixtures cover nested menus, typed values, disabled nodes, duplicate labels and conditional flows. YAML fixtures use flow-style syntax for exact equivalence.
