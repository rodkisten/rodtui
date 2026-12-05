# Arquitetura do RodTUI: baseline atual e auditoria histórica

## Current baseline · 2026-12-05

PR [#4](https://github.com/rodkisten/rodtui/pull/4) is merged into main at [d834760](https://github.com/rodkisten/rodtui/commit/d83476057eb57accbdaab093b1e4242219af1923). The public Rust SDK, declarative IR, composition engine, native widget CLI, shared styles and responsive layout engine coexist with RodLang and legacy commands. The PR passed formatting, Clippy, Rust tests, PTY and release build. Orb verified 103 tests on the merged revision (job `73897409-0fce-4a2d-8a56-cf286a1357b3`, 17.239 s). The [main CI](https://github.com/rodkisten/rodtui/actions/runs/47554264223) was still running at the last recorded check. Full widget parity, stable releases and exhaustive interactive validation are not claimed.

The following original audit describes the pre-merge revision c583415, not the current implementation. Its missing-feature statements are historical. Current entrypoint: `src/main.rs` delegates to `src/lib.rs`; public modules include `ir`, `composition`, `layout_engine`, `style`, `widgets_cli` and `lang`. See `src/lib.rs` for the actual command inventory.

## Historical audit (c583415)

Auditoria verificada sobre o estado do código-fonte e testes na base (`main` / `c583415`), utilizando **Ratatui `0.30.2`** (`ratatui-widgets 0.3.2`, `ratatui-core 0.1.2`), **Crossterm `0.29`**, **Clap `4.5`**, **Nucleo-matcher `0.3`**, **jaq (`jaq-core 3.1.2`, `jaq-std 3.0.4`, `jaq-json 2.0.3`)**, **Serde / serde_json / serde_yaml_ng `0.10`**, **csv `1.3`** e **unicode-width `0.2`**.

---

## 1. Arquitetura Atual e Estrutura de Módulos

O projeto atualmente é uma única crate binária (`rodtui`, `src/main.rs`) sem workspace multi-crate e sem `src/lib.rs` (não há API pública de biblioteca ainda).

Módulos em `src/`:

- `src/main.rs`: entrada CLI (`Cli`, `Commands`), dispatch e escrita em stdout com tratamento de `BrokenPipe`.
- `src/registry.rs`: structs Clap (`ChooseArgs`, `ConfirmArgs`, `InputArgs`, `TableArgs`, `ViewportArgs`, `BlockArgs`, `ListStyleArgs`), enums (`ThemePreset`, `BorderKind`, `TextAlignment`, `CaseMode`, `ListLayout`, `PreviewPosition`, `OutputFormat`, `TableOutput`), `ThemePalette`, `resolve_theme` e `CliColor`.
- `src/catalog.rs`: subcomandos `registry`, `schema` e `run` baseados em introspecção do grafo Clap (`Cli::command()`), cobrindo apenas `choose`, `confirm` e `input`.
- `src/choice.rs`: modelo de estado puro `ChoiceState` com `nucleo-matcher` (`Smart`, `Sensitive`, `Insensitive`), ordenação por score, multiseleção, limite e preservação de índices originais.
- `src/choose.rs`: loop de eventos e renderizador Ratatui do `choose` (e adaptação para `menu`), incluindo preview via `sh -c` / `cmd /C` com `PreviewCache` síncrono.
- `src/input.rs`: coleta de itens de argumentos posicionais, arquivos (`--input-file`) e stdin (linhas ou NUL, `--dedupe`).
- `src/output.rs`: serialização de saída do `choose` (`text`, `json`, `index`, `--print0`).
- `src/form.rs`: estado puro `InputState` (edição Unicode por escalares, validação `required`/`min_length`/`max_length`/`char_limit`, senha) e renderizadores `confirm` e `input`.
- `src/table.rs`: `TableStateModel` e renderizador interativo `table` com filtro fuzzy por célula, multiseleção e saída `text`/`json`/`csv`/`index`.
- `src/menu.rs`: árvore hierárquica `Item` (JSON/YAML), navegação com breadcrumb e `‹ Back`, preview de texto estático e diagnóstico `MNU001`.
- `src/flow.rs`: grafo direcionado multi-etapa (`rodtui flow`) sobre `choose`, `confirm` e `input`, com `variables`, `save_as`, interpolação `${...}`, condições (`equals`/`not_equals`/`exists`), `next_on_false`, redação `sensitive` e `--dry-run`.
- `src/data.rs`: subcomando headless `rodtui data` para JSON/JSONL/CSV/TSV com `--query` (`jaq`), `--select`, `--filter`/`--equals`, `--sort`/`--descending`, `--count`, `--group-by`, `--limit`.
- `src/layout.rs`: motor declarativo de layout recursivo (`rodtui layout`) com `Row`, `Column`, `Panel`, `Text`, `Progress`, `Sparkline`, `List`, `Table`, `Tabs`, `Status`, `Details`, `View`, `Button`, `Spacer`, `Divider`, foco, mouse, modal/confirm, visibilidade condicional e `--widget SIZE:JSON`.
- `src/runtime.rs`: avaliador determinístico de eventos (`rodtui events` e `runtime::dispatch`) com ações `set`, `emit`, `when`, `show`, `hide`, `toggle` e referências `$event.*` / `$state.*`.
- `src/config.rs`: decodificação JSON/YAML (`decode`), captura de linhas vizinhas, cálculo de distância de edição para sugestões `"Did you mean"` e diagnósticos `CFG001`/`CFG002`.
- `src/config_cli.rs`: subcomandos `validate`, `check`, `convert`, `fmt` (`--check`) e `explain`.
- `src/diagnostic.rs`: tipo estruturado `Diagnostic` e `DiagnosticBatch` com formatação colorida, diff de sugestão, `RODTUI_ERROR_FORMAT` (`json`/`yaml`/`plain`) e links de documentação.
- `src/terminal_backend.rs`: wrapper `TerminalBackend(CrosstermBackend<Stderr>)` que consulta posição de cursor via `/dev/tty` no Unix para não poluir stdout.
- `src/terminal_session.rs`: guarda RAII `TerminalSession` gerenciando raw mode, alternate screen, bracketed paste, limpeza inline opcional e restauração no `Drop`.

---

## 2. Comandos Existentes na CLI

Comandos registrados em `src/main.rs`:
`choose`, `confirm`, `input`, `registry`, `schema`, `run`, `flow`, `data`, `table`, `menu`, `layout`, `validate`, `check`, `convert`, `fmt`, `explain`, `events`.

---

## 3. Widgets e Layouts Disponíveis vs Ratatui 0.30.2

Widgets disponíveis no Ratatui `0.30.2` (`ratatui-widgets 0.3.2`, feature `all-widgets` ativa por padrão):
`Block`, `Paragraph`, `List`, `Table`, `Tabs`, `Gauge`, `LineGauge`, `Scrollbar`, `Clear`, `Sparkline`, `BarChart`, `Chart`, `Canvas`, `calendar::Monthly`, `Fill`, `RatatuiLogo`, `RatatuiMascot`.

Estado atual no RodTUI:
- `choose` usa `Block`, `Paragraph`, `List`, `Scrollbar`, `Clear`.
- `confirm` / `input` usam `Block`, `Paragraph`, `Clear`.
- `table` usa `Block`, `Paragraph`, `Table`, `Scrollbar`, `Clear`.
- `layout` expõe internamente `row`, `column`, `panel` (usa `Block`), `text` (usa `Paragraph`), `progress` (usa `Gauge`), `sparkline` (`Sparkline`), `list` (`List`), `table` (`Table`), `tabs` (`Tabs`), `status` (`Paragraph`), `details` (`Paragraph`), `view`, `button` (`Paragraph`), `spacer`, `divider`, além de overlay modal (`Clear` + `Block` + `Paragraph`).
- **Ausentes**: comandos CLI dedicados de componentes (`text`, `block`, `row`, `column`, `center`, `grid`, `stack`, `split`, `spacer`, `gauge`, `line-gauge`, `scrollbar`, `clear`, `sparkline`, `bar-chart`, `chart`, `calendar`, `canvas`, `fill`, etc.), modo `--emit` / `--render`, composição NDJSON via stdin/pipes, `BarChart`, `Chart`, `Calendar`, `Canvas`, `LineGauge`, `Fill` e `Scrollbar` standalone.

---

## 4. Sistemas Atuais (Layout, Estilo, Runtime, Eventos, Data, Diagnósticos)

- **Sistema de Layout (`src/layout.rs`)**:
  - Suporta `Row`, `Column`, `Panel` (borda e padding), `View` (páginas controladas por source), `Spacer`, `Divider`.
  - `Size`: `fixed`, `percent`, `min`, `max`, `fill` em formato objeto (`{"fixed": 3}`) ou via `--widget SIZE:JSON` (`N`, `N%`, `N*`).
  - Faltam: `Center`, `Grid`, `Stack`, `Split`, constraints em string uniforme (`20`, `30%`, `1fr`, `2/3`, `min(10)`, `max(40)`), `min/max-width/height`, `margin`, `overflow`, `direction`, e comandos CLI componíveis (`rodtui row`, `rodtui column`, etc.).
- **Sistema de Estilos (`src/registry.rs` e `src/layout.rs`)**:
  - Duas representações separadas e incompatíveis:
    1. `ThemePreset` (`rod`, `graphite`, `dracula`, `nord`, `gruvbox`, `monochrome`), `BlockArgs` e `ListStyleArgs` usados por `choose`, `confirm`, `input`, `table`, `menu`.
    2. `Paint { fg, bg, bold }` e `Border` usados apenas por `layout.rs` (sem `ThemePreset`, sem tokens semânticos `success`/`warning`/`destructive`/`info`, sem `italic`/`dim`/`underline`/`reverse`, sem utility classes, sem bordas parciais).
- **Runtime e Estado (`src/runtime.rs` e `src/layout.rs`)**:
  - `runtime.rs` possui um avaliador funcional de eventos com fila (`VecDeque`), limite de orçamento (`16384` ações, `1024` eventos), match exato / `*` / `prefix.*` e referências `$event.payload`, `$event.source`, `$state.*`.
  - `layout.rs` mantém `runtime_state: BTreeMap<String, Value>` e `Interaction` (índices preorder para foco, seleção, scroll e hits de mouse).
  - Faltam: computed/derived values com `jaq`, batch updates explícitos, binding bidirecional unificado de props (`$state.*` em propriedades gerais), renderização condicional geral (`when`), e keybindings declarativos (`--bind` / `bindings` por tecla).
- **Eventos e Keybindings**:
  - Cada componente interativo (`choose`, `form`, `table`, `layout`) implementa seu próprio `match key.code` hardcoded. Não há motor unificado de keybindings, aliases de teclas ou `--bind`.
- **Fuzzy Finder e Preview**:
  - `choose` usa `nucleo-matcher` com `Smart`/`Sensitive`/`Insensitive`, highlight de caracteres (`match_indices`), multiseleção, `--select-1`, `--layout`, `--preview` (síncrono via `sh -c`, com cache por string, sem timeout, sem cancelamento, sem debounce, sem scroll de preview, sem exclusões/prefixo/sufixo combinados, sem select-all/deselect-all/toggle-all, sem navegação circular configurável ou itens desabilitados nativos no `choose`).
- **Integração com `jaq`**:
  - Presente apenas em `src/data.rs` para `--query` em registros JSON/JSONL/CSV/TSV. Ainda não integrada em expressões de estado/binding nem data sources declarativos reutilizáveis.
- **Diagnósticos**:
  - Bem estruturados (`CFG001`, `CFG002`, `MNU001`, `FLW001`, `RUN001`), com `DiagnosticBatch` e sugestão de campos próximos por distância de edição.
- **Testes existentes (todos passando atualmente)**:
  - 46 unit tests em `src/`.
  - 5 testes em `tests/catalog_cli.rs`.
  - 5 testes em `tests/choose_cli.rs`.
  - 6 testes em `tests/flow_cli.rs`.
  - 4 testes em `tests/forms_cli.rs`.
  - 8 testes PTY Python (`choose_pty.py`: 3, `forms_pty.py`: 4, `flow_pty.py`: 1).
  - Não há ainda testes unitários de `TestBackend` (snapshots de renderização), nem testes de NDJSON/composição, nem testes para `table`/`menu`/`data`/`layout` PTY/CLI completos.

---

## 5. Lacunas de Implementação e Problemas de Retrocompatibilidade a Preservar

1. **Fragmentação de modelos declarativos**: `catalog.rs` (`DeclarativeDocument` para `choose`/`confirm`/`input`), `layout.rs` (`Document`/`Node` próprio), `menu.rs` (`Vec<Item>`), `flow.rs` (`FlowDocument`) não compartilham uma IR unificada de componente (`type`, `id`, `key`, `props`, `layout`, `style`, `state`, `events`, `slots`, `children`).
2. **Retrocompatibilidade obrigatória**:
   - `rodtui run` com `{version: 1, component: ..., args: ...}` deve continuar funcionando exatamente igual.
   - `rodtui layout` com `{version: 1, root: ...}` e `--widget SIZE:JSON` / `--child JSON` deve continuar funcionando.
   - `choose`, `confirm`, `input`, `table`, `menu`, `flow`, `data`, `validate`, `check`, `convert`, `fmt`, `explain`, `events`, `registry`, `schema` devem manter flags, formatos de saída e exit codes (`0`, `1`, `2`, `130`).
3. **Preview bloqueante no `choose`**: `run_preview_command` executa processo filho de forma síncrona sem timeout nem limite de saída.
4. **Detecção de capacidades de terminal**: não existe `rodtui terminal capabilities --json` nem fallback explícito de TrueColor (`COLORTERM`) / `--viewport`.

---

## 6. Matriz de Cobertura Inicial

| Capacidade / Widget | Estado | Observações verificadas |
| :--- | :--- | :--- |
| CLI base (`choose`, `confirm`, `input`, `table`, `menu`, `flow`, `data`) | Implemented | Testados por unit + CLI + PTY |
| Registry / Schema (`registry`, `schema`, `run`) | Partial | Cobre apenas `choose`, `confirm`, `input` |
| IR Declarativa Unificada (`type`, `id`, `key`, `props`, `layout`, `style`, `state`, `events`, `slots`, `children`) | Planned | Modelo fragmentado entre `catalog.rs` e `layout.rs` |
| Composition Engine (`--emit`, `--render`, NDJSON) | Planned | Ausente |
| Layout Engine (`row`, `column`, `block`, `center`, `grid`, `stack`, `split`, `spacer`) | Partial | `row`, `column`, `panel`, `spacer` existem apenas dentro de `rodtui layout` |
| Ratatui `Block`, `Paragraph`/`Text`, `List`, `Table`, `Tabs`, `Gauge`, `Sparkline`, `Clear` | Partial | Usados internamente ou via `layout.rs`; sem CLI própria / `--emit` |
| Ratatui `LineGauge`, `Scrollbar`, `BarChart`, `Chart`, `Calendar`, `Canvas`, `Fill` | Planned | Não expostos em `layout` nem CLI (exceto `Scrollbar` interno em `choose`/`table`) |
| Sistema de estilos & tokens semânticos (`primary`, `success`, `warning`, `destructive`, `info`, utility classes) | Partial | `ThemePreset` apenas em widgets interativos; `layout.rs` usa `Paint` simples |
| Fuzzy Finder (`choose`) | Partial | `nucleo-matcher` funcional; faltam operadores combinados, `select-all`/`toggle-all`, `--bind`, preview assíncrono/scroll |
| Preview Engine | Partial | Comando shell síncrono apenas em `choose` e preview texto em `menu` |
| Interaction Engine (keybindings normalizados, `--bind`, focus manager unificado) | Partial | Eventos `runtime.rs` + foco em `layout.rs`; sem keybindings configuráveis |
| State Engine (store centralizado, `$state.*`, computed `jaq`, batch) | Partial | `BTreeMap` + `$state.*` básico em `text`/`progress`/`visible` |
| Data Sources reutilizáveis (`static`, `stdin`, `file`, `command`, `state` + `jaq`) | Partial | Apenas subcomando `rodtui data` |
| Componentes compostos (`Select`, `MultiSelect`, `Checkbox`, `Radio`, `Spinner`, `Alert`, `Badge`, `Statusbar`, `Dialog`, `Textarea`, `CommandPalette`) | Planned | Apenas `Button`, `Status`, modal de `layout.rs` e `choose`/`confirm`/`input` |
| Terminal capabilities (`terminal capabilities --json`, `--viewport`, TrueColor fallback) | Partial | `TerminalSession` + `TerminalBackend` sólidos; falta detecção/comando explícito |
| DX (`components`, `describe`, `examples`, `kitchen-sink`, `render`, `init`, completions) | Partial | Existem `registry`, `schema`, `validate`, `convert`, `fmt`, `explain` |
| Kitchen Sink & Documentação | Partial | Scripts e fixtures em `examples/kitchen-sink/`; faltam demos de composição e app Kitchen Sink |
| SDKs externos / IPC / Plugins / Terminal PTY embutido | Deferred | Documentados em `docs/roadmap/future.md` |
