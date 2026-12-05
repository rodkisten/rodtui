# RodTUI Future Roadmap (Documented Only — Not Implemented in Current Initiative)

## Current baseline · 2026-12-05

PR [#4](https://github.com/rodkisten/rodtui/pull/4) is merged into main at [d834760](https://github.com/rodkisten/rodtui/commit/d83476057eb57accbdaab093b1e4242219af1923). The public Rust SDK, declarative IR, composition engine, native widget CLI, shared styles and responsive layout engine coexist with RodLang and legacy commands. The PR passed formatting, Clippy, Rust tests, PTY and release build. Orb verified 103 tests on the merged revision (job `73897409-0fce-4a2d-8a56-cf286a1357b3`, 17.239 s). The [main CI](https://github.com/rodkisten/rodtui/actions/runs/47554264223) was still running at the last recorded check. Full widget parity, stable releases and exhaustive interactive validation are not claimed.

## Next priorities

1. Audit widget option parity across CLI, JSON/YAML and SDK; add executable examples.
2. Unify interaction, focus, state and keybindings while preserving legacy behavior.
3. Extend RodLang callbacks and collection operators with regression tests.
4. Improve live data, bounded streaming, cancellation and effects.
5. Publish verified documentation/playground and checksum-verified releases.

Este documento registra iniciativas futuras fora do escopo da entrega atual do framework declarativo, incluindo motivação, dependências prováveis, desafios técnicos e esboços de API. **Nenhuma dependência adicional deve ser adicionada para estas iniciativas nesta fase.**

---

## 1. SDKs Externos

### TypeScript SDK / JSX / React Reconciler
- **Motivação:** Permitir construir TUIs reativas com TypeScript/JSX aproveitando o runtime Ratatui do `rodtui` como renderizador nativo sem depender de Node-pty ou bindings pesados de terminal em JS.
- **Dependências:** Protocolo versionado em NDJSON/JSON-RPC sobre stdio ou Unix socket; reconciler customizado (ex.: `react-reconciler`) emitindo patches na IR do `rodtui`.
- **Desafios:** Latência de serialização entre processos em atualizações de alta frequência; sincronização de estado local de componentes (scroll, cursor) com reconciliação remota; tipagem sincronizada via JSON Schema gerado pelo `rodtui schema`.
- **Possível API:**
  ```tsx
  import { Column, Text, Select, render } from "@rodtui/sdk";
  render(<Column gap={1}><Text bold>Projects</Text><Select id="proj" multi /></Column>);
  ```

### Go SDK & Python SDK
- **Motivação:** Expor o mesmo motor declarativo para automações em Python (ML/DevOps CLIs) e Go sem reimplementar widgets TUI.
- **Dependências:** Geração automática de tipos a partir de `rodtui schema` e `rodtui registry`; transporte stdio/socket ou FFI C-ABI.
- **Desafios:** Gerenciamento de ciclo de vida de processo filho em sinais (`SIGINT`, `SIGWINCH`) e propagação de TTY quando o host já controla stdin/stdout.

---

## 2. Comunicação Externa Avançada e Controle Remoto

### JSON-RPC, RODTUI Protocol Versionado, Unix Socket, `rodtui ctl` e WebSocket
- **Motivação:** Permitir dashboards persistentes atualizados em tempo real por daemons, scripts de build ou ferramentas externas como **Orb** e **Rodlog**.
- **Dependências:** Runtime assíncrono (`tokio` apenas quando IPC for introduzido), framing JSON-RPC 2.0 / NDJSON sobre Unix domain sockets com permissões `0600` e transporte WebSocket opcional.
- **Desafios:** Autenticação/autorização local, backpressure quando produtores enviam eventos mais rápido que a taxa de redraw, recuperação limpa de sockets órfãos após crash e isolamento contra injeção de comandos.
- **Possível API:**
  ```sh
  rodtui serve dashboard.yaml --socket /tmp/rodtui.sock
  rodtui ctl --socket /tmp/rodtui.sock patch --target progress --prop value=85
  ```

---

## 3. Componentes Avançados

- **Terminal embutido via PTY:** Exigiria `portable-pty` e parser VT (`vt100` / `vte`), trazendo desafios de repasse de teclas (`Esc`, `Ctrl+C`), mouse e resize aninhado.
- **CodeEditor completo:** Requer rope/gap-buffer (`ropey`), treesitter (`tree-sitter`), undo/redo estrutural, multi-cursor e folding — escopo de editor dedicado.
- **Kanban, DependencyGraph, Gantt, NetworkGraph:** Exigem layout automático de grafos (Sugiyama/force-directed) e desenho Unicode/Braille complexo sobre células de terminal.
- **HexViewer & DataGrid editável avançado:** Requer virtualização 2D por chunks de arquivo/memória, edição inline com validação por célula e ordenação multi-coluna persistente.
- **ImageViewer (Kitty / Sixel / iTerm2):** Exige detecção de protocolo gráfico por terminal, bypass seguro sem corromper o buffer do Ratatui e fallback ASCII/half-block.
- **Drag and drop avançado:** Depende de tracking contínuo de mouse (`EnableMouseCapture` + movimento) e suporte consistente em clientes SSH/mobile (como Termius).

---

## 4. Framework Avançado

- **Registry remoto / Marketplace / Componentes distribuídos:** Exigiria assinatura criptográfica de manifestos, verificação de integridade e sandboxing estrito.
- **Plugin system & WASM plugins:** Exigiria runtime `wasmtime` ou `extism`, ABI estável para props/eventos/renderização em células e orçamento de CPU/memória.
- **Hot reload & DevTools completos / Time-travel debugging:** Requer watcher de arquivos (`notify`), log imutável de snapshots de estado/ações (event sourcing) e inspetor de árvore/geometria lado a lado.
- **State persistence avançada & Undo/redo global:** Serialização automática de estado com versionamento/migração e pilha de comandos reversíveis.
- **Reconciliação incremental sofisticada & Portals avançados:** Diffing completo de árvore virtual com chaves estáveis, z-index stacks arbitrários e clipping por região.
- **Animações complexas:** Integração opcional com `tachyonfx` ou timelines por frame com easing, respeitando `reduced-motion` e conexões SSH lentas.
- **CSS-like responsive utilities completas & Sistema headless completo:** Engine completa de breakpoints/media queries e primitivas headless desacopladas por slots arbitrários.
- **Fontes de dados remotas (HTTP, SSE, WebSocket):** Requer cliente HTTP (`reqwest`), TLS, tratamento de credenciais/redação e políticas de retry/backoff.
