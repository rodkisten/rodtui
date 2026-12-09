import { readFileSync, writeFileSync } from 'node:fs'

const escape = (value) =>
  String(value ?? '').replace(/[&<>{}]/g, (char) => '&#' + char.charCodeAt(0) + ';')

for (const name of ['rodtui', 'rodlang']) {
  const catalog = JSON.parse(readFileSync('public/generated/' + name + '-api.json', 'utf8'))
  const lines = [
    '---',
    'title: ' + name + ' Rust API',
    'description: Generated from rustdoc.',
    '---',
    '',
    '[Documentation coverage](/coverage)',
    '',
  ]

  for (const item of catalog.items) {
    lines.push('## ' + escape(item.path), '', escape(item.kind), '', escape(item.docs), '')
  }

  const output = lines.join('\n')

  if (Buffer.byteLength(output) > 1024 * 1024) {
    throw new Error('API reference exceeds 1 MiB: ' + name)
  }

  writeFileSync('content/docs/' + name + '-api.mdx', output)
}
