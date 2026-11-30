# Composition Engine

Definido em [composition.rs](../../src/composition.rs) e [widgets_cli.rs](../../src/widgets_cli.rs).

## Modos de Operação (`--emit` / `--render` / `--static`)

Todo componente e container expõe a mesma interface de composição:

1. `--emit`: serializa o nó normalizado e validado em JSON compacto de uma única linha (NDJSON) para `stdout`, sem nenhum texto adicional.
2. `--render`: consome filhos NDJSON via `stdin` (quando container e `stdin` não é TTY) e abre o viewport interativo (`--viewport auto|inline|fixed:N|fullscreen`) no terminal controlador (`stderr` / `/dev/tty`).
3. `--static`: renderiza deterministicamente via `Ratatui TestBackend` para `stdout`, permitindo testes automatizados, snapshots e pré-visualizações em pipes sem TTY (`--ansi` opcional para preservar cores).
4. `--no-stdin`: desabilita explicitamente a leitura de componentes via `stdin` quando o stream estiver redirecionado para outro fim.

## Composição Aninhada via Pipes

```sh
{
  rodtui text "Workspace" --bold --emit
  {
    rodtui text "Explorer" --width 30% --emit
    rodtui text "Editor" --width 1fr --emit
  } | rodtui row --gap 1 --emit
  rodtui text "Ready" --fg muted --emit
} | rodtui column --border rounded --padding 1 --render --static
```

## Segurança e Validação

- Nenhum `eval` de shell é utilizado.
- Cada linha NDJSON é validada ao entrar no container pai, reportando o número exato da linha e o caminho do componente inválido em caso de erro.
- Streams acima de 16 MiB são rejeitados de forma determinística.

## Application export

`rodtui render app.yaml --emit-document` emits the entire normalized application as one JSON line, preserving state, computed expressions, sources and event metadata. `--emit` remains root-only for NDJSON component pipelines. Legacy documents with event handlers that cannot yet be translated are rejected with a migration hint; use the legacy `layout` command until conversion is implemented.

## Legacy event migration

Global legacy `bindings` become IR `events`; widget `on` maps become component events. Supported actions: set, toggle, show, hide, emit, when (recursive branches). Migration is serialization only, not event execution. The legacy modal/confirmation dispatcher still requires `layout`. Run `bash examples/composition/migration-kitchen-sink.sh` for the export contract.
