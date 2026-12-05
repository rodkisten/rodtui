# Sistema de Estilos e Utility Classes

Definido em [style.rs](../../src/style.rs).

## Precedência de Resolução

A resolução de estilo é determinística e segue estritamente a ordem:

```text
defaults / estilo herdado < tema < variant < utility classes (esquerda → direita) < propriedades explícitas
```

Exemplo:

```sh
rodtui text "Build completed" --class "fg-success bold px-2" --fg warning
```

Neste caso, `--fg warning` vence `fg-success`, enquanto `bold` e `px-2` permanecem aplicados.

## Tokens Semânticos

Todos os widgets e classes utilizam os mesmos tokens:

`background`, `foreground`, `primary`, `secondary`, `accent`, `muted`, `border`, `success`, `warning`, `destructive`, `info`.

## Cores Aceitas

- Tokens semânticos (`primary`, `success`, `warning`, `destructive`, `info`, `muted`, `border`, `accent`, `secondary`, `foreground`, `background`)
- Nomes ANSI (`black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan`, `gray`, `dark-gray`, `light-*`, `white`, `reset`/`default`)
- Cores indexadas (`ansi:0` .. `ansi:255`)
- RGB hexadecimal (`#RGB` ou `#RRGGBB`)

Quando o terminal não suporta TrueColor (`COLORTERM` ausente), cores RGB são aproximadas automaticamente para `ansi:256` ou paleta ANSI-16; quando `NO_COLOR` está definido, cores são removidas preservando modificadores (`bold`, `dim`, `underline`, `reverse`).

## Utility Classes Suportadas

- Cor: `fg-<token|cor>`, `bg-<token|cor>`
- Modificadores: `bold`, `italic`, `dim`, `underline`, `reverse`
- Espaçamento: `p-<n>`, `px-<n>`, `py-<n>`, `pt-<n>`, `pr-<n>`, `pb-<n>`, `pl-<n>`, `m-<n>`, `mx-<n>`, `my-<n>`, `gap-<n>`
- Bordas: `border-none`, `border-plain`, `border-rounded`, `border-double`, `border-thick`
- Layout/Texto: `w-full`, `h-full`, `truncate`, `wrap`, `text-left`, `text-center`, `text-right`
