# 🦀 rodtui Progress Log

## RodMotion P0 foundation

Added deterministic timing and five easing curves with reduced-motion handling and unit tests. Standalone serializable AnimationSpec and Effect identifiers added. Root animation IR, interactive reveal and native TachyonFX dissolve adapter implemented. Compilation verification, easing mapping and other effects remain pending. See [motion reference](motion/README.md).

## Current baseline · 2026-12-05

PR [#4](https://github.com/rodkisten/rodtui/pull/4) is merged into main at [d834760](https://github.com/rodkisten/rodtui/commit/d83476057eb57accbdaab093b1e4242219af1923). The public Rust SDK, declarative IR, composition engine, native widget CLI, shared styles and responsive layout engine coexist with RodLang and legacy commands. The PR passed formatting, Clippy, Rust tests, PTY and release build. Orb verified 103 tests on the merged revision (job `73897409-0fce-4a2d-8a56-cf286a1357b3`, 17.239 s). The [main CI](https://github.com/rodkisten/rodtui/actions/runs/47554264223) was still running at the last recorded check. Full widget parity, stable releases and exhaustive interactive validation are not claimed.

> This is a living implementation record. Do not mark an item complete until the code or workflow is present and validated.

## 2026-11-22 · Inception

**Changed:** Established README, architectural specification, implementation phases, educational Rust comment rule, test/report protocol, and release/installer design.

**Strategy:** Documentation-first bootstrap; preserve the distinction between standalone rodtui and consumer xi. Use Ratatui + an isolated Crossterm backend; Clap for CLI; a shared typed component registry for CLI/schema/SDK.

**Validation:** Documentation, installer source, CI and release workflows committed. No Rust workspace, binary, workflow run, or release has yet been verified. Curl installation is not ready until a release exists.

**How to test today:**
```sh
git clone https://github.com/rodkisten/rodtui.git
cd rodtui
test -f README.md && test -f ARCHITECTURE.md && echo "Documentation present"
```

**Next:** Bootstrap Cargo workspace, implement `rodtui --help` and `rodtui choose`, add terminal restoration tests, and activate CI. Then publish the first checksum-verified release and enable curl installation.

## Historical phase status (inception snapshot)

- [x] Product boundaries and documentation
- [ ] Cargo workspace and compiling CLI
- [ ] Native Ratatui adapter
- [ ] First interactive choose demo
- [x] CI workflow scaffold
- [ ] CI run and Rust checks verified
- [x] Installer and release workflow source
- [ ] Release artifacts and end-to-end curl installation verified
- [ ] Gum baseline parity
- [ ] Ratatui widget coverage
- [ ] Declarative runtime
- [ ] Animation and streaming
- [ ] Playground

## Reporting template

### YYYY-MM-DD · Block title

**Changed:** Files and user-visible behavior.

**Strategy:** Why this approach and what was deliberately deferred.

**Tests executed:** Exact commands and results.

**How to test:** Copy-pasteable commands with expected output.

**Known limitations:** Gaps, risks, and failed checks.

**Next:** Highest-value follow-up block.

## 2026-11-22 · Phase 1: first interactive Rust command

**Changed:** Added Cargo package manifest, commented Rust entry point, `choose` widget, selection state tests, and gitignore. Changed the renderer to stderr so stdout carries only the selected value. Updated the release build to tolerate the initial absence of a Cargo.lock.

**Strategy:** Start with one cohesive CLI-to-terminal vertical slice rather than prematurely splitting into many crates. Isolate selection state from terminal rendering and use an RAII guard for cleanup.

**Tests executed:** Not executed: the available container lacks Cargo and could not resolve github.com. GitHub file writes succeeded; compilation and runtime behavior are unverified.

**How to test:**
```sh
git clone https://github.com/rodkisten/rodtui.git
cd rodtui
cargo fmt --all -- --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo run -- choose Deploy Build Test
cargo run -- choose Production Staging --title Environment
```

**Known limitations:** No checked-in Cargo.lock yet, no PTY integration tests, no fuzzy search, no public SDK, and no published release. The current UI requires interactive stdin and stderr. CI may identify compiler or formatting issues requiring a follow-up patch.

**Next:** Fix any compiler/CI failures, commit a Cargo.lock, add TestBackend snapshots and PTY cleanup tests, then extract reusable public SDK APIs.

## 2026-11-24 · Local baseline validation

**Changed:** Added the generated `Cargo.lock` so local builds resolve a reproducible dependency set. Applied `rustfmt` formatting to `src/main.rs` and `src/choose.rs` after the format check found two layout differences.

**Strategy:** Validate the checked-in command locally without relying on a workflow run. The interactive command was exercised through a pseudo-terminal, including arrow-key navigation, Enter selection, and the selected value on stdout.

**Tests executed:** `cargo fmt --all -- --check` passed; `cargo test` passed (2 tests); `cargo clippy --all-targets -- -D warnings` passed; `cargo build --release` passed; pseudo-terminal interaction selected `Build` successfully. `./target/release/rodtui choose Deploy Build Test` outside a TTY returned the expected `choose requires an interactive terminal` error.

**How to test:** Run `cargo run -- choose Deploy Build Test --title "Pick a task"` in a real terminal, use ↑/↓ or j/k, and press Enter. The selected item is written to stdout; the interface is rendered to stderr.

**Known limitations:** The GitHub CI and release workflow files are present, but no workflow run or release was validated as part of this local check. The command currently requires stdin and stderr to be terminals; `/dev/tty` support and terminal cleanup integration tests remain future work.

**Next:** Add deterministic Ratatui `TestBackend` rendering tests and a terminal cleanup integration test, then extract reusable public SDK APIs.

## 2026-11-24 · Typed choose configuration and compact viewport

**Changed:** Added the first typed component registry in `src/registry.rs` and moved `choose` arguments into it. The component now defaults to a content-sized inline viewport, with explicit `--fullscreen` support. Added configurable dimensions, placement, borders, padding, prompt, instruction visibility, initial selection, highlight spacing, and named/RGB/indexed colors. Advanced namespaced aliases mirror the typed registry.

**Strategy:** Use one Rust type model as the source for Clap today and for schemas, documentation, and SDK types later. Map declarative values directly to Ratatui types while keeping terminal lifecycle and event handling inside the renderer. Preserve list state between frames so long lists retain their scroll offset.

**Checks executed:** `cargo fmt --all -- --check`, `cargo check`, `cargo clippy --all-targets -- -D warnings`, `cargo build`, and CLI help generation completed successfully. A pseudo-terminal smoke selected `Build` in both modes and confirmed that compact mode stays inline while `--fullscreen` enters the alternate screen. Automated unit tests were not run in this block.

**How to test:** Run `cargo run -- choose Deploy Build Test --title "Choose a task"` for the compact themed viewport. Add `--fullscreen` for the alternate screen. Run `cargo run -- choose --help` to inspect all supported flags and aliases.

**Known limitations:** This is the first registry slice rather than the complete Ratatui coverage matrix. The inline renderer still reads keyboard events from stdin instead of a separate controlling TTY. Declarative YAML/JSON generation and Gum compatibility aliases remain pending.

**Next:** Publish the branch for mobile terminal review, then add registry metadata/schema generation and extend the same model to `confirm` and `input`.

## 2026-11-24 · Shared themes and responsive instructions

**Changed:** Added reusable `rod`, `graphite`, `dracula`, `nord`, `gruvbox`, and `monochrome` theme presets to the typed registry. Explicit color flags now override semantic theme tokens individually. Added full, compact, minimal, hidden, and automatic instruction modes; automatic mode chooses copy from the resolved terminal width.

**Strategy:** Keep theme values semantic so future components share a coherent palette without duplicating color constants. Preserve complete CLI control by resolving the preset first and applying explicit color flags afterward. Keep instruction density separate from viewport sizing so mobile terminals receive readable shortcuts automatically.

**Checks executed:** `cargo fmt --all -- --check`, `cargo check`, strict Clippy, and CLI help generation completed successfully. A Clippy warning for a lazy boolean closure was corrected. A pseudo-terminal smoke confirmed Dracula RGB tokens, automatic minimal instructions at width 30, inline viewport behavior, and cancellation exit code 130.

**How to test:** Run `cargo run -- choose Deploy Build Test --theme dracula`, then compare `--theme nord`, `--theme gruvbox`, and `--theme monochrome`. Use `--width 30` to see compact instruction copy and `--instruction-mode full` to force the complete line.

**Known limitations:** Presets currently live in compiled registry data; user-defined theme files and configuration precedence are pending. Color capability detection and `NO_COLOR` support remain future work.

**Next:** Add registry metadata and schema generation, then reuse theme and viewport contracts for `confirm` and `input`.

## 2026-11-24 · Complete choose vertical slice

**Changed:** Completed `choose` as an end-to-end shell feature. Candidates now combine positional arguments, repeatable files, and piped stdin with line or NUL delimiters and optional stable deduplication. Added live fuzzy search through `nucleo-matcher`, smart/sensitive/insensitive case modes, score sorting or preserved input order, initial queries, multiselection, selection limits, preselected original indices, responsive search UI, bracketed paste, resize handling, and empty-result rendering. Added text, original-index, and structured JSON stdout contracts, NUL output, noninteractive unique-match selection, clean broken-pipe behavior, and distinct success/no-match/error/cancel exit codes.

**Strategy:** One pure `ChoiceState` owns original indices, visible fuzzy order, cursor, query, and stable selections. Terminal code translates Crossterm events into state transitions and renders Ratatui widgets; input collection and output encoding remain independent modules. This keeps CLI, future SDK, and declarative runtime behavior aligned while allowing deterministic tests without a terminal.

On Unix, the Ratatui backend sends inline cursor-position queries through
the controlling terminal. The PTY suite keeps both stdin and stdout piped,
so it catches terminal escape bytes leaking into stdout as well as raw-mode
or alternate-screen cleanup failures.

**Tests executed:** Six state/input/output/terminal unit tests, five compiled-binary pipeline tests, and three pseudo-terminal tests passed. Coverage exercises arguments, files, line and NUL stdin, fuzzy unique matching, deduplication, JSON structure, original index output, no-match code `1`, invalid-input code `2`, inline multiselect, spaces inside fuzzy queries, fullscreen cancellation, terminal restoration, bracketed-paste cleanup, and clean stdout. Formatting, strict Clippy, release build, and the complete local suite passed before publication; CI runs the same locked checks and PTY harness.

**How to test:** Run `printf 'Deploy\nBuild\nTest\n' | cargo run -- choose --filter --multi --output json`. Type `bu`, press Tab to mark, then Enter. For a noninteractive contract, run `printf 'Deploy\nBuild\nTest\n' | cargo run -- choose --filter --query bld --select-1 --output json`. See `docs/CHOOSE.md` for complete examples.

**Known limitations:** Mouse selection, preview panes, disabled/grouped structured items, user theme files, shell completion generation, and Windows piped-stdin controlling-terminal behavior remain outside this `choose` baseline. The current JSON input surface is line-oriented strings; structured item metadata belongs to the registry/schema block.

**Next:** Build `confirm` and `input` as one complete form-interaction vertical slice reusing terminal lifecycle, themes, viewports, stdout contracts, and integration harnesses.

## 2026-11-25 · Complete confirm and input vertical slice

**Changed:** Added themed `confirm` and Unicode-aware single-line `input` commands through the real CLI. Both support compact inline and explicit fullscreen surfaces, responsive instructions, every shared theme and semantic color override, borders, padding, placement, terminal cleanup, optional machine output, noninteractive automation, and distinct cancellation/error contracts. `confirm` includes configurable labels/default focus and direct y/n keys. `input` includes cursor editing, word/line shortcuts, bracketed paste, required/min/max/character-limit validation, password masking, stdin seeds, trimming control, text/JSON output, and inline validation errors. Empty piped `choose` input now exits quietly with no-match code `1`.

**Strategy:** Extract terminal ownership from `choose` into one RAII session shared by all interactive components. Keep text editing and validation in a pure `InputState`; rendering translates that state into Ratatui widgets without owning business rules. Preserve shell conventions: confirmation uses exit `0` for yes and `1` for no, input returns accepted data on stdout, and all UI remains on stderr.

**Tests executed:** The block adds two pure Unicode editing/validation tests, four compiled-binary form pipeline tests, and three controlling-terminal tests covering negative confirmation, validation recovery, fullscreen cancellation, terminal restoration, bracketed-paste cleanup, and stdout JSON. CI executes these beside the complete choose suite, strict Clippy, formatting, and locked release build.

**How to test:** Run `rodtui confirm 'Deploy production?' --theme dracula --output json`. Run `rodtui input --title Release --placeholder v1.0.0 --required --min-length 3`. For a noninteractive pipeline run `printf 'release/next\n' | rodtui input --read-stdin --accept --required --output json`. See `docs/FORMS.md` for the complete contract.

**Known limitations:** This slice intentionally remains single-line; multiline editing, history, shell completion, async validators, and external editor integration belong to future components. Password masking protects the terminal display, not shell history or downstream consumers.

**Next:** Generate registry metadata and JSON Schema from the typed component definitions, then add declarative execution using the same contracts.

## 2026-11-25 · Runtime registry, JSON Schema, and declarative execution

**Changed:** Added `rodtui registry`, `rodtui schema`, and `rodtui run`. Registry output discovers `choose`, `confirm`, and `input` directly from the compiled Clap command graph and exposes flags, semantic dotted aliases, position/repetition, JSON types, enums, defaults, and help. Schema generation emits Draft 2020-12 component variants with strict argument objects. Declarative version-1 JSON documents translate canonical or dotted properties into argv, pass through Clap validation, and dispatch the existing component implementations. Added compact output, component filtering, stdin/file documents, dry-run argv inspection, three checked-in examples, full documentation, noninteractive CLI integration tests, and a real declarative confirmation PTY test.

**Strategy:** Treat the executable CLI graph as the source of truth instead of duplicating component definitions in a second runtime. JSON translation is deliberately narrow and versioned: primitives and arrays become normal flags/positionals, unknown keys fail, and only interactive components can execute. Re-parsing resolved argv delegates conflicts, requirements, enum checks, and defaults back to Clap.

**Tests executed:** The block adds three pure registry/translation tests, five compiled-binary registry/schema/declarative tests, and one controlling-terminal declarative test on top of the choose/forms suites. Coverage includes component discovery, enum/default/alias metadata, strict schemas, arrays, booleans, dotted layout aliases, dry runs, unsupported versions, unknown properties, stdin JSON, output preservation, exit-code preservation, and shared terminal cleanup.

**How to test:** Run `cargo run -- registry --component choose`, `cargo run -- schema --component input`, `cargo run -- run --dry-run examples/input.json`, and `cargo run -- run examples/confirm.json`. See `docs/DECLARATIVE.md`.

**Known limitations:** Version 1 accepts JSON only; YAML/TOML adapters, hosted schema publication, generated language SDKs, migrations, and arbitrary Ratatui widget trees remain future blocks. A document read from stdin consumes that stream, so stdin-backed component values should be embedded in the document or the document should be read from a file.

**Next:** Add declarative multi-component flows with conditional transitions and shared variables while preserving the same registry and terminal contracts.

## 2026-11-25 · Conditional multi-step flow runtime

**Changed:** Added `rodtui flow` as a complete graph runtime over `choose`,
`confirm`, and `input`. Versioned JSON flows now support initial variables,
structured per-step results, `save_as` aliases, recursive typed interpolation,
equality/inequality/existence/truthy conditions, explicit transitions,
negative-confirmation branches, skipped-step records, sensitive result
redaction, transition-cycle limits, dry-run planning, compact reports, and
stable completed/rejected/no-match/cancelled exit semantics. Added interactive
and automated release examples, pure runtime tests, compiled-binary contracts,
a real two-screen PTY integration, CI coverage, architecture notes, and a full
flow guide.

**Strategy:** Model composition as a directed graph around existing component
documents rather than adding another UI layer. Each interpolated step still
passes through registry property resolution and Clap parsing before it calls
the production component. Maintain separate internal and report contexts so
sensitive values remain useful to later steps while stdout receives only a
redaction marker. Validate the whole graph before terminal acquisition, and
bound transitions so loops are supported without allowing infinite execution.

**Tests executed:** The implementation adds three pure flow tests, six
compiled-binary flow tests, and one controlling-terminal flow test. GitHub CI
runs these together with all existing choose, forms, registry, schema, and
declarative tests, strict Clippy, formatting, and the locked release build.

**How to test:** Run `cargo run -- flow --dry-run
examples/release-flow.json`, then `cargo run -- flow
examples/automated-flow.json` for the noninteractive complete path. Finally run
`cargo run -- flow examples/release-flow.json`, enter a release, choose an
action, and verify both true and false confirmation routes. See
`docs/FLOWS.md` for the complete contract.

**Known limitations:** Version 1 remains JSON-only and supports the three
implemented interactive components. Conditions are intentionally declarative
rather than an arbitrary expression language. Dry-run shows the primary static
route but cannot predict conditions or negative branches. Redaction protects
the report, not a secret deliberately interpolated into visible UI copy.

**Next:** Generate a first-class flow JSON Schema from the component registry,
then add structured menu items and grouped/disabled choices as the next full
component vertical slice.

## 2026-11-30 · Initial layout milestone

Implemented: native constraints and Flex, responsive grid and auto rows, text overflow, cross-axis alignment, independent gaps, initial intrinsic sizing, weighted grow/shrink/basis, horizontal wrapping and cell aspect ratios. User visually validated alignment, intrinsic sizing and weighted flex. The wrapping commit initially failed compilation (E0609); the validation was moved to LayoutProps in 7e57e77. Rebuild and visual confirmation remain pending. Do not merge before green checks. Layout maintenance only: vertical wrap, auto wrapped height, parent sizes, grapheme handling and complex intrinsic sizing are deferred unless needed to fix a real defect.

Next: [post-layout roadmap](ROADMAP.md). No new compilation performed in this documentation block.

## 2026-11-30 · Native widget options, first slice

Gauge and LineGauge now accept fractional ratio; Gauge supports native Unicode rendering. Tabs accepts native divider and left/right padding. Shared IR retains options. TachyonFX selected for future motion work. Compilation and kitchen sink verification pending. Sparkline and independent styles remain next.

## Native widget parity · selection and indicator colors

User screenshot confirmed release build, installation, fractional gauges, tab decorations and NDJSON for 600f3a7. Added independent filled/unfilled indicator colors and tab highlight colors, and removed redundant value from ratio emission. Native rendering retained. New changes await compilation; invalid optional colors currently fall back to theme defaults. Sparkline and custom line symbols remain pending.

## Native widget parity · Sparkline direction

User confirmed the 8f2307c release build, colors, tabs and ratio emission. Mise shim shadowing was diagnosed; absolute installed binary works. Added Sparkline direction to CLI and shared IR using native rendering. Compilation pending; upstream documentation endpoint unavailable during this block. Custom sets and missing samples deferred until pinned API verification.

## 2026-11-30 · Sparkline gaps and LineGauge symbols

User validation confirmed the release build and right-to-left Sparkline rendering from commit 7afaf56. This block adds native Sparkline absent samples, absent symbol/style, three-level and nine-level bar sets, plus native LineGauge filled/unfilled symbols. The CLI keeps the existing numeric `--data` surface and adds repeatable `--sample VALUE|null` for nullable data. Ratatui remains responsible for rendering. Compilation and visual verification of this block are pending.

## 2026-11-30 · Sparkline CSV samples

User validation confirmed native absent samples and LineGauge symbols from commit 76d9406. The preferred nullable-series CLI is now `--samples 1,3,null,0,7`, using Clap's comma delimiter. The singular `--sample` remains a visible alias and may still be repeated, so existing scripts keep working. The older numeric-only `--data` contract is unchanged.


## 2026-12-01 · Sparkline CSV validation

Validated on a real mobile SSH terminal after commit de80300. The full local update script completed successfully: tests passed, `cargo check` passed, the release profile compiled, and the binary was installed to `~/.local/bin/rodtui`. The Sparkline kitchen sink rendered nullable samples distinctly, including the configured absent symbol/color, native bar set, right-to-left direction, and the LineGauge symbol customization. NDJSON emission preserved `null`, `bar_set`, and `absent_symbol`.

The preferred nullable series syntax remains `--samples 1,3,null,0,7,4`; the singular `--sample` alias is retained for compatibility.

## 2026-12-01 · Native BarChart groups and per-bar styling

Expanded BarChart parity using Ratatui's native Bar, BarGroup, and BarChart APIs. The CLI now prefers CSV for simple bars via `--bars A:1,B:2` while preserving `--bar` as a visible alias. Native group gap, bar symbol sets, grouped datasets, global bar/value/label colors, rich per-bar text/styles, and rich group JSON are represented in the shared IR. Existing flat `bars` documents remain valid as an unlabeled first group. Compilation and terminal validation of this block are pending.

## 2026-12-01 · BarChart validated and Chart parity expanded

User validation confirmed the native BarChart block on a real mobile SSH terminal: local tests/check/release installation passed, CSV bars rendered, BarGroup labels/gaps rendered, rich per-bar colors/text rendered, and NDJSON preserved grouped data. Chart now exposes multiple datasets, preferred CSV point input, all current native marker families including custom chars, line/scatter/bar/area graph types, area fill baseline, dataset colors, native axis labels/alignment/styles, all legend positions including hidden, and native legend visibility constraints. Automatic bounds now derive from dataset values when explicit bounds are omitted. Compilation and terminal validation of the Chart changes are pending.

## 2026-12-01 · Ratatui target aligned and Canvas parity expanded

The lockfile already resolved Ratatui 0.30.2 while Cargo.toml declared the compatible range starting at 0.30.0. Because current Chart and Canvas parity work relies on 0.30.2 APIs, Cargo.toml now pins `=0.30.2` and the parity documentation names that exact target. Canvas now exposes all 0.30.2 marker families, native background color, low/high map resolution, native Context layers, per-shape marker switches, FilledLine, labels with basic modifiers, and the existing line/rectangle/circle/points/map primitives. The rodlog diagnostic-card screenshot was also recorded as a consumer validation target. Compilation and visual validation of Chart and Canvas remain pending.

## 2026-12-01 · Command enum size regression fixed

Strict Clippy validation after the Chart/Canvas parity block reported `large_enum_variant`: `ChartArgs` had grown to at least 1160 bytes while the next-largest `Commands` payload (`ContainerArgs`) was about 856 bytes. `Commands::Chart` is now boxed. This is an internal representation change only: Clap provides `Args` and `FromArgMatches` implementations for `Box<T>`, so the `rodtui chart` CLI and dispatch contract remain unchanged. No lint suppression was added. Re-run fmt, Clippy, tests and release build to validate the fix and the pending Chart/Canvas block.

## 2026-12-01 · Chart/Canvas validated; native List and Table state expanded

Real mobile SSH validation confirmed the Chart and Canvas block after boxing ChartArgs: tests/check/release installation passed, multi-dataset Chart rendering worked, area/scatter overlays and legends rendered, Canvas layers/background/maps rendered, and NDJSON preserved the new properties. The octant Canvas marker displayed replacement glyphs in the tested iPhone terminal/font, so octant support is retained for parity but documented as terminal-font dependent rather than treated as a geometry failure.

List now exposes Ratatui 0.30.2 direction, highlight spacing, highlight symbol, repeated highlight symbol, scroll padding and selection colors through CLI/IR. The legacy interactive Table command now exposes column spacing, native table flex, footer, selected column, Left/Right column navigation, and independent column/cell highlight colors. The declarative Table renderer now mirrors native widths, footer, column spacing, flex, row/column/cell highlight styles, selection symbol/spacing, selected column and persistent row offset. Commands::Table is boxed to keep the top-level enum compact as this surface grows. Compilation and terminal validation of this block are pending.


## 2026-12-01 · List kitchen sink interaction corrected

The first List stateful kitchen sink had mistakenly passed `--static`, so the previous screenshot validated native rendering and initial state but not keyboard interaction. The primary List example now runs through the real inline interactive runtime with a fixed five-row viewport; the multi-line example remains static on purpose for deterministic rendering coverage. No Rust runtime change was required because List was already focusable and handled navigation through the shared interactive event loop.


## 2026-12-01 · Bottom-to-top List navigation fixed

Real interactive validation exposed a runtime mismatch: Ratatui's `ListDirection::BottomToTop` reverses visual placement while RodTUI's shared event loop was still applying navigation deltas directly to logical item indices. This made Up/Down and j/k feel inverted on screen. Each focusable now stores a visual-to-logical navigation sign; bottom-to-top list/select/multi-select widgets use -1 while all other focusables use +1. A regression test covers both normal and reversed visual order. No key-specific special case or lint suppression was added.

## 2026-12-01 · Calendar event styles and full Scrollbar skinning

Calendar parity now exposes CalendarEventStore-backed rich events in addition to the legacy highlight-day list. Events can target an ISO date or a day in the displayed month and carry foreground/background plus bold/italic/underline/dim/reverse modifiers. Today styling can be disabled or themed independently; month, weekday, highlight, and surrounding-day colors are independently configurable. The CLI now rejects impossible reference dates rather than silently clamping day values.

Scrollbar parity now exposes viewport_content_length for proportional thumbs, the native single/double symbol sets, custom begin/end/track/thumb symbols (including explicit hidden track/endcaps), and independent styles for every scrollbar part. Standalone Scrollbar remains state-driven rather than directly focusable, matching Ratatui's separation of widget and ScrollbarState. Compilation and terminal validation are pending.


## 2026-12-01 · Calendar and Scrollbar validated on mobile terminal

Real mobile SSH validation confirmed the Calendar/Scrollbar parity block. The local update completed successfully through release compilation and installation. Calendar rendered the December 2026 month header, weekday header, adjacent-month days, legacy highlighted dates, independently styled rich events, and the current/reference-day styling as configured. The second calendar variant confirmed header visibility controls.

Scrollbar validation confirmed vertical and horizontal orientations, proportional thumb sizing from `viewport_length`, native symbol-set rendering, custom colors, and NDJSON preservation of `orientation`, `position`, `symbol_set`, `total`, and `viewport_length`. The standalone scrollbar remains state-driven as intended. The recurring `_termius_si_precmd: function definition file not found` message is external to RodTUI and was not changed here.

## 2026-12-01 · Scrollable virtual page for interactive dashboards

Mobile fullscreen validation exposed a structural viewport problem: when the iOS keyboard reduced terminal height, RodTUI recomputed the root layout directly inside the smaller frame, collapsing fixed-height dashboard panels and clipping their content instead of preserving a tall document. Interactive rendering now uses a bounded off-screen TestBackend page at the root's intrinsic height and copies a vertical slice into the real terminal frame. The page therefore retains its natural layout while the visible terminal acts as a viewport.

Global page scrolling supports mouse wheel, PageUp/PageDown, Home/End, Ctrl-U/Ctrl-D, and Up/Down or j/k when the focused widget does not consume vertical navigation (or has reached its selection edge). Tabs keep Left/Right selection while Up/Down scrolls the page. An automatic native vertical scrollbar appears on the right only when the page exceeds the viewport. Mouse capture is enabled and restored by TerminalSession RAII. Allocation is bounded to four million off-screen cells. Regression tests cover scroll clamping and preservation of natural page height.


## 2026-12-01 · Virtual page TestBackend never-type fix

Local compilation of the virtual-page scrolling runtime exposed an error-type mismatch: Ratatui 0.30.2's TestBackend is infallible, so Terminal::new and Terminal::draw return Result values whose error type is the never type rather than std::io::Error. render_interactive_page now returns Buffer directly and destructures those infallible results using the same pattern already used by render_static. No unwrap, lint suppression, or synthetic error conversion was added.

## 2026-12-01 · Paragraph rich lines and Block multi-title parity

With formatting, Clippy, unit tests, and PTY interaction green on the previous checkpoint, the next parity block expands Ratatui Paragraph and Block primitives. Text now accepts rich Line JSON with independently styled spans, line alignment, all standard Ratatui text modifiers, native wrap trimming, and native horizontal/vertical Paragraph scroll offsets. Intrinsic-height measurement understands rich lines so virtual-page sizing remains stable.

Container chrome now supports the native Block title position, multiple top/bottom titles, independently aligned rich titles, and simple title foreground/background styles while preserving the existing border-title surface. Rich title and line JSON share the same style vocabulary. Compilation and visual validation of this block are pending.

## 2026-12-01 · Native Gauge labels/styles and rich Tabs parity

The previous rich Text/Block checkpoint is green across formatting, Clippy, unit tests, PTY tests, and release build. Gauge/LineGauge now preserve Ratatui's native label behavior: when no label is supplied the widget renders its own percentage; supplied plain labels are no longer rewritten by RodTUI, and rich Span/Line labels are supported. Gauge style and filled bar style are now separate, while LineGauge exposes independent filled/unfilled foreground, background, and full Style JSON. LineGauge-only flags are rejected on Gauge rather than silently ignored.

Tabs now accepts rich Line titles, rich Span dividers, rich Line padding, full highlight Style JSON, and native deselection through select(None). Runtime selection state tracks whether a focusable selection is active so a deselected Tabs widget remains visually deselected until Left/Right navigation activates the first/last tab. A regression test covers that transition.

## 2026-12-01 · Rich ListItem and Table Row/Cell parity

The rich-text vocabulary now reaches native ListItem, Row and Cell. The composable List CLI accepts repeatable `--item-json` objects with styled spans or multiple lines while retaining ListState selection, multi-select markers, direction, highlight spacing and scroll offset. Declarative Table rows may now be plain arrays or native-style row objects with `cells`, row style, explicit height, top margin and bottom margin; each cell may contain text, spans or multiple rich lines.

The legacy interactive `rodtui table` selector also accepts repeatable `--row-json`. Rich rows are projected to plain text for fuzzy matching and machine-readable output, while authored Row/Cell styles render when the filter query is empty. During an active fuzzy query, match highlighting intentionally takes priority over authored span styling so matched graphemes remain unambiguous. This keeps filtering semantics and output compatibility intact without maintaining a parallel hidden data model. The preceding Gauge/Tabs checkpoint was preserved by rebasing this block onto the current branch head.
