import { readFileSync, writeFileSync } from 'node:fs'

const escape = (value) =>
  String(value ?? '').replace(/[&<>{}]/g, (char) => '&#' + char.charCodeAt(0) + ';')

function renderMembers(catalog, ids, lines, seen = new Set()) {
  for (const id of ids ?? []) {
    if (seen.has(id)) continue
    seen.add(id)

    const item = catalog.index[id]
    if (!item) continue

    const [kind, definition] = Object.entries(item.inner)[0] ?? []
    if (item.name && item.visibility !== 'crate') {
      lines.push('### ' + escape(item.name), '', escape(kind), '', escape(item.docs), '')
    }

    if (kind === 'impl') {
      renderMembers(catalog, definition.items, lines, seen)
    }
  }
}

for (const name of ['rodtui', 'rodlang']) {
  const catalog = JSON.parse(readFileSync('public/generated/' + name + '-api.json', 'utf8'))
  const lines = ['---', 'title: ' + name + ' Rust API', 'description: Generated from rustdoc.', '---', '']

  for (const item of catalog.items) {
    lines.push('## ' + escape(item.path), '', escape(item.kind), '', escape(item.docs), '')

    const definition = item.definition[item.kind]
    if (!definition || typeof definition !== 'object') continue

    const ids = [
      ...(definition.items ?? []),
      ...(definition.variants ?? []),
      ...(definition.impls ?? []),
      ...(definition.implementations ?? []),
      ...(definition.kind?.plain?.fields ?? []),
      ...(definition.kind?.tuple ?? []).filter((id) => id != null),
    ]

    renderMembers(catalog, ids, lines)
  }

  writeFileSync('content/docs/' + name + '-api.mdx', lines.join('\n'))
}
