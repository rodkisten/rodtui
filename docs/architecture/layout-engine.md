# Layout Engine

Definido em [layout_engine.rs](../../src/layout_engine.rs) sobre o solver nativo de `ratatui::layout::Layout`.

## Containers Disponíveis

- `row`: distribui filhos horizontalmente (`Direction::Horizontal`).
- `column`: distribui filhos verticalmente (`Direction::Vertical`), usando altura intrínseca para widgets folha quando `height` não é especificado.
- `block`: desenha borda/título/padding (`Ratatui Block`) e organiza filhos internamente.
- `center`: centraliza o filho horizontal e verticalmente com `Flex::Center`.
- `grid`: distribui filhos em linhas e colunas (`--columns` ou `--template-columns`).
- `stack`: sobrepõe filhos na mesma `Rect` em ordem de declaração (ideal para `dialog`, `clear` e overlays).
- `split`: divide o espaço entre painéis usando `--direction` e `--sizes`.
- `spacer`: preenche espaço flexível sem sobrescrever células.
- `separator`: desenha linha horizontal (`─`) ou vertical (`│`).

## Constraints Suportadas

`20` (células fixas), `30%` (percentual), `1fr` / `2fr` (peso flexível), `min(10)`, `max(40)`, `2/3` (razão), `auto`, `clamp(10, 30%, 60)` e objetos legados (`{"fixed": 20}`).

## Garantias de Geometria

- Toda subtração de margem/padding utiliza aritmética saturada (`saturating_sub`).
- Áreas com largura ou altura zero retornam antes de renderizar widgets, evitando panics em terminais estreitos ou durante resize.
- Índices de foco em árvore permanecem determinísticos quando filhos estão ocultos por `visible` ou `when`.
