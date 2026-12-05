# Progresso de Implementação: Declarative Terminal UI Framework

## Current baseline · 2026-12-05

PR [#4](https://github.com/rodkisten/rodtui/pull/4) is merged into main at [d834760](https://github.com/rodkisten/rodtui/commit/d83476057eb57accbdaab093b1e4242219af1923). The public Rust SDK, declarative IR, composition engine, native widget CLI, shared styles and responsive layout engine coexist with RodLang and legacy commands. The PR passed formatting, Clippy, Rust tests, PTY and release build. Orb verified 103 tests on the merged revision (job `73897409-0fce-4a2d-8a56-cf286a1357b3`, 17.239 s). The [main CI](https://github.com/rodkisten/rodtui/actions/runs/47554264223) was still running at the last recorded check. Full widget parity, stable releases and exhaustive interactive validation are not claimed.

Originally developed on `feat/declarative-tui-framework`.
Base: `main` (`c583415`)

## Checklist Geral

- [x] Auditoria inicial do repositório (`docs/architecture/current-state.md`)
- [x] Documentação do roadmap futuro (`docs/roadmap/future.md`)
- [x] Baseline de formatação (`cargo fmt`) e lockfile (`Cargo.lock`) alinhados ao CI
- [x] Representação intermediária unificada (IR declarativa + JSON/YAML + validação)
- [x] Composition Engine (`--emit`, `--render`, `--static`, NDJSON via stdin/pipes)
- [x] Layout Engine (`row`, `column`, `block`, `center`, `grid`, `stack`, `split`, `spacer`, constraints)
- [x] Sistema de estilos compartilhado, tokens semânticos, temas e utility classes
- [ ] Cobertura completa dos widgets nativos do Ratatui 0.30.2 (CLI + YAML + JSON + `--emit` + testes)
- [ ] Evolução do Fuzzy Finder (`choose`/`menu`) e compatibilidade documentada (`fzf.md`, `gum.md`)
- [ ] Preview Engine reutilizável (cancelamento, timeout, limites, debounce, scroll, wrap)
- [ ] Interaction Engine unificado (eventos, ações, `--bind`, focus manager)
- [ ] State Engine unificado (store, bindings, computed via `jaq`, renderização condicional)
- [ ] Data Sources declarativos reutilizáveis (`static`, `stdin`, `file`, `command`, `state` + `jaq`)
- [ ] Componentes compostos sobre primitivas públicas + slots básicos
- [ ] Terminal capabilities (`terminal capabilities --json`, `--viewport`, fallback de cores)
- [ ] Developer Experience (`components`, `describe`, `schema`, `validate`, `examples`, `kitchen-sink`, `render`, `init`, completions)
- [ ] Kitchen Sink interativo e exemplos executáveis (`examples/composition/`)
- [ ] Validação completa, documentação final e atualização da PR

## Registro de Checkpoints

### 2026-11-30 · Auditoria inicial e baseline
- Inspecionados todos os módulos em `src/`, testes em `tests/`, workflows em `.github/workflows/` e exemplos em `examples/`.
- Verificado que `cargo test --workspace`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all -- --check` e os 3 scripts PTY (`choose_pty.py`, `forms_pty.py`, `flow_pty.py`) passam no baseline.
- Documentado o estado atual em [current-state.md](architecture/current-state.md) e o escopo adiado em [future.md](roadmap/future.md).

### 2026-11-30 · Composition checkpoint: lossless application export
- Existing IR, widget CLI and NDJSON engine inspected on branch head `0f1e5d8`.
- Added `render --emit-document` for complete normalized application export; root-only `--emit` remains compatible with component pipes.
- Enforced the 16 MiB NDJSON limit for direct SDK calls and rejected unsupported legacy event migration rather than silently losing handlers.
- Added regression tests for state round-trip and legacy binding rejection. Remote runner rejected the baseline request with HTTP 400; new tests not executed here.
- Next: finish legacy event conversion, verify composition contracts and complete the layout engine checklist before advancing to interaction and effects.

### 2026-11-30 · Legacy event migration
- Added typed conditional actions to IR and translation of global/local set, toggle, show, hide, emit and conditional action maps.
- Legacy modal/confirmation dispatcher remains explicitly unsupported by migration. IR event execution is a separate pending Interaction Engine task.
- Added round-trip regression coverage and executable composition migration kitchen sink. Compilation and execution pending CI/local verification.

### 2026-11-30 · Responsive layout and static rendering
- User screenshots verified CLI pipes, static rendering and JSON/YAML stdin export.
- Corrected wide-glyph continuation serialization, intrinsic horizontal chrome, stable split sizing for hidden children, terminal-width default for file rendering, monochrome gauges and bounded static allocations.
- Added regression tests and responsive CLI kitchen sink. Compilation and manual verification pending.

### Responsive grid sizing
- Followed repository rust-pro and memory-safety-patterns guidance: borrowed child slices, bounded arithmetic and regression tests.
- Added responsive minimum track width to CLI and IR, shared track selection, row-aware intrinsic measurement and intrinsic allocation for grids and lists.
- Manual screenshots confirmed prior Unicode and gauge changes; wide snapshots wrap on narrow physical terminals. Compilation of this checkpoint remains pending.

### Grid row policies and box measurement
- Previous responsive grid checkpoint validated locally at 12, 25, 38 and 80 cells, including portrait and landscape Termius screenshots.
- Added `auto_rows` / `--auto-rows` with intrinsic, fixed and flexible track sizing; omitted preserves flexible rows. Intrinsic row rendering measures actual column rectangles.
- Layout spacing overrides now participate in intrinsic measurement; minimum dimensions cannot reclaim margins.
- Pending compilation and visual validation. General flex shrink, scroll and RenderContext refactor remain open.

### Native flex distribution
- Grid fixed heights visually validated in portrait and landscape by the user.
- Exposed all seven native Ratatui Flex modes through container CLI and shared IR, including Legacy. No custom distribution solver.
- Added CLI kitchen sink and parity policy. Build and execution pending. CSS grow/shrink/basis and wrapping remain extensions, not native Flex modes.
