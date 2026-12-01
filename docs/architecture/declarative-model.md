# Modelo Declarativo Unificado (IR)

O `rodtui` unifica CLI, streams NDJSON, documentos YAML/JSON e API Rust sobre uma única Representação Intermediária definida em [ir.rs](../../src/ir.rs).

## Estrutura de um Componente (`ComponentSpec`)

```yaml
version: 1
type: select
id: projects
key: project-picker
props:
  multi: true
  search: fuzzy
  cycle: true
layout:
  width: 1fr
  min-height: 5
style:
  border: rounded
  padding: [1, 2]
state:
  bind: selectedProjects
events:
  select:
    - type: emit
      event: project.selected
slots: {}
children: []
```

### Campos

- `version`: versão do contrato (`1`). Opcional em nós filhos, padrão `1`.
- `type` (alias `component`): tipo canônico do componente (`text`, `block`, `row`, `column`, `center`, `grid`, `stack`, `split`, `spacer`, `separator`, `list`, `table`, `tabs`, `gauge`, `line_gauge`, `scrollbar`, `clear`, `sparkline`, `bar_chart`, `chart`, `calendar`, `canvas`, `fill`, `select`, `multi_select`, `choose`, `confirm`, `input`, `textarea`, `checkbox`, `radio`, `spinner`, `alert`, `badge`, `status`, `statusbar`, `keybindings`, `command_palette`, `button`, `dialog`, `details`, `view`, `menu`).
- `id`: identificador único validado em toda a árvore; usado para roteamento de foco, bindings locais e diagnóstico.
- `key`: chave estável para reconciliação e preservação de estado entre re-renderizações.
- `props`: propriedades específicas do widget.
- `layout`: restrições dimensionais (`width`, `height`, `min_width`, `min_height`, `max_width`, `max_height`, `gap`, `padding`, `margin`, `align`, `justify`, `direction`, `overflow`, `visible`, `when`, `columns`, `template_columns`, `sizes`).
- `style`: aparência visual, bordas, tokens semânticos, tema, variante, classes utilitárias e estilos condicionais (`selected`, `focus`, `disabled`).
- `state`: binding declarativo (`bind`, `initial`).
- `events`: mapa de eventos do componente para listas de `ActionSpec`.
- `slots`: subcomponentes nomeados (`header`, `footer`, `item`, `empty`, `preview`).
- `children`: lista ordenada de `ComponentSpec`.

## Envelope de Aplicação (`AppDocument`)

Documentos completos podem envolver o nó raiz com estado global, expressões computadas (`jaq`), fontes de dados e keybindings:

```yaml
version: 1
theme: nord
state:
  progress: 35
  selected: null
computed:
  summary: '"Progress: " + ($state.progress | tostring) + "%"'
sources: {}
bindings: []
events: []
root:
  type: column
  children: []
```

## Ações e Serialização YAML/JSON

Enums de ação usam representação *internally tagged* (`tag = "type"`), evitando completamente tags específicas de YAML como `!Set` ou `!Emit`:

```yaml
- type: set
  key: status
  value: ready
- type: emit
  event: project.selected
```

## Compatibilidade

- `panel` normaliza para `block`; `paragraph` normaliza para `text`; `divider` normaliza para `separator`; `progress` normaliza para `gauge`.
- Constraints aceitam formato string (`30%`, `1fr`, `min(10)`, `max(40)`, `2/3`, `auto`, `clamp(10, 30%, 60)`), inteiro (`20`) e objetos legados (`{fixed: 20}`, `{percent: 30}`, `{fill: 1}`).
