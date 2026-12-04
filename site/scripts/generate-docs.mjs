import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'

const catalog = JSON.parse(
  execFileSync(
    'cargo',
    [
      'run',
      '--quiet',
      '--manifest-path',
      '../crates/rodlang/Cargo.toml',
      '--example',
      'browser_catalog',
    ],
    { encoding: 'utf8' },
  ),
)
mkdirSync('content/docs', { recursive: true })
mkdirSync('public/generated', { recursive: true })
writeFileSync('public/generated/functions.json', JSON.stringify(catalog, null, 2))
const lines = [
  '---',
  'title: Function reference',
  'description: Generated from the Rust function registry.',
  '---',
  '',
  'This reference is generated from the canonical Rust registry.',
  '',
]

for (const family of [...new Set(catalog.map((f) => f.family))]) {
  lines.push('## ' + family, '')

  for (const f of catalog.filter((f) => f.family === family))
    lines.push(
      '### ' + f.name,
      '',
      '`' +
        f.name +
        '(' +
        f.params.map((p) => p.name + ': ' + p.kind).join(', ') +
        ') → ' +
        f.returns +
        '`',
      '',
    )
}

writeFileSync('content/docs/functions.mdx', lines.join('\n'))
