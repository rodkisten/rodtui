# RodLang — Genesis (v0.1 design draft)

RodLang is a declarative, reactive, native and polyglot language for terminal interfaces and Unix automation. It lives in the RodTUI repository, in an independent Rust crate at crates/rodlang. RodTUI remains the first host; the language must not depend on Ratatui. Existing JSON/YAML commands and schemas remain supported.

## CLI contract (planned)
All language tooling belongs under rodtui lang: run, call, eval, dev, repl, check, lint, fmt, fix, explain, exports, inspect, ast, tokens, highlight, schema, test, bench, lsp, convert, init. Integrate selective rendering with the existing layout command (not a replacement render command). Use file.rod::Symbol for exported entry points. Generate function help and shell completions from signatures. Support positional/named typed arguments, --args-json, --args-file, --stdin PARAM, raw/JSON/NDJSON/YAML output. Reserve stdout for results, stderr for diagnostics, /dev/tty for interactive rendering; explicit exit codes. Support stdin source and shebang via env -S. Reject ambiguous input and non-renderable return types.

## 🎪 Syntax proposal

Directives use a mandatory # prefix: #state, #derive, #resource, #effect, #watch, #layout, #component, #theme, #style, #if, #else, #match, #for, #slot, #keybind, #permissions, #main, #test and #bench. These are planned constructs, not all implemented. Imperative fn, let, return, import, export and function-level if remain ordinary keywords. Exported layouts use export #layout. Attributes use @ (e.g. @deprecated, @pure, @memo); their placement and effects must be validated. $name denotes a reference and $(...) explicit external execution. #region and #endregion are tooling-only folding markers; #! is reserved for a first-line shebang. Comments use // or /* */; color literals are quoted. Unknown directives should produce contextual suggestions. The parser must distinguish directives from custom widgets without guessing.
Braces delimit blocks; indentation is not semantic. Two-space formatter; newline or semicolon separates statements, with explicit continuation rules. Commas in collections and arguments. Single/double quoted strings, triple quoted foreign blocks, interpolation, // and /* */ comments. Lowercase native widgets, PascalCase custom components, $state references, on:event handlers, bind:property bindings. Units: terminal cells, %, fr, ms, s, m. Specify operator precedence, escaping, Unicode spans and foreign-block boundaries before freezing syntax.

```text
export fn sum(a: int, b: int) -> int {
  return a + b
}

export #layout Header(title: string) {
  row {
    text $title bold fg=cyan
  }
}

export #layout Dashboard {
  #state { count = 0 }
  column gap=1 {
    Header title="Workspace"
    text $count
    button "Increment" on:click={ count += 1 }
  }
}

#main Dashboard
```

Imports support named symbols, aliases, namespaces and reexports. Only exported symbols are callable externally. Importing or checking a module must never execute it. Calling a function executes only reachable dependencies, not main or unrelated resources. Functions may return Layout; the host can render that value. Resolve relative imports from the importing file; diagnose cycles and duplicate symbols. Define private/public visibility, lexical scopes, typed parameters/defaults, records, lists, unions, null, return types and entry-point rules. No implicit shell evaluation.

## Architecture
Tree-sitter grammar in JavaScript generates C parser; Rust consumes CST, lowers to typed AST with source spans, resolves names and types, checks semantics and lowers to shared interface IR. Reuse existing RodTUI layout engine through an adapter, not a second renderer. Incremental syntax parsing via Tree-sitter; semantic query/cache initially simple, evaluate Salsa only with evidence. Widget schema is single source of truth for properties, types, events, bindings, docs and completions. Keep language core independent of terminal host; split runtime/LSP crates only when justified.

## Reactive runtime
Typed state, derived values, stable keyed collections, conditional rendering, scoped keybindings, component props/slots/events/two-way bindings. Semantic click activation supports keyboard and mouse. Event payloads expose typed values. Batch updates, track dependencies, detect cycles and invalidate affected widgets. Resources expose data/loading/error/status, support refresh, cache, timeout, retry, debounce, cancellation and bounded streaming. Hot reload preserves compatible state; inspector exposes state, events, tree, diagnostics and process metrics.

## Unix and polyglot
Explicit exec(program, args...) avoids shell interpolation; shell substitution and tagged Bash/Zsh/Node/Python/jq/awk blocks are future syntax, not implicit execution. Pass dynamic data as arguments or stdin, never concatenate untrusted shell source. Native jq via existing jaq dependency where appropriate. Support line/NDJSON streaming, exit status, cancellation, timeouts, bounded output and separate stderr. Explicit permissions for external effects; filesystem/network confinement requires OS sandbox, not just a manifest. No execution in parser, formatter, lint, LSP or imports.

## Diagnostics and tooling
Stable diagnostic codes, severity, byte spans, related labels, notes, suggested edits and applicability. Ariadne or Miette for terminal rendering; strsim plus scope/type/widget-aware candidate filtering for Did you mean. Never suggest invalid properties or inaccessible symbols. Safe fixes only by default, preview diff and require review for uncertain edits. JSON/NDJSON protocol can integrate Rodlog, Orb and CodeMirror 6. Lint presets and TOML configuration; security restrictions cannot be disabled by lint suppression. Initial rules: unknown widget/property/event, type mismatch, cycles, unused state/import, missing stable key, external effects in render, missing debounce, unbounded stream, blocking action, conflicting keybind, unreachable component, deprecated property, keyboard accessibility, redundant container, prefer native jq. Formatter preserves comments and foreign code indentation, is idempotent. Tree-sitter highlight/injection/indent/local queries; VS Code TextMate + LSP, Neovim/Zed/Helix Tree-sitter + LSP, CodeMirror 6 Lezer or adapter. LSP completion, hover, definitions, rename, diagnostics and code actions.

## Milestones
1. Genesis: independent crate, specification, grammar corpus, parser/CST/AST, rich diagnostics, symbol resolution, check/exports/highlight, CLI namespace.
2. Typed functions, selective call/layout entry points, module imports, argument parsing and existing layout adapter.
3. Reactive state, bindings, events, actions, components and resources.
4. Unix effects, jaq, streaming, permissions and foreign language injections.
5. Formatter, lint/fix, LSP, editor integrations and incremental semantic benchmarks.
6. Dev mode, inspector, REPL and Studio.

Each feature requires grammar, examples, docs, diagnostics and tests. Use cargo test, fmt, clippy -D warnings, snapshots, fuzz/property tests and Criterion benchmarks. No performance claims without measurement. JSON/YAML conversion must reject unrepresentable behavior instead of silently dropping it.

## Status
Design draft; syntax examples and CLI contracts are proposals until implemented and tested. Existing RodTUI CLI uses layout, run, check, fmt, convert and explain; namespace avoids collisions.
