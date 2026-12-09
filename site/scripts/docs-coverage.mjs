import { readFileSync, writeFileSync } from 'node:fs'

const report = {}

for (const name of ['rodtui', 'rodlang']) {
  const catalog = JSON.parse(readFileSync('public/generated/' + name + '-api.json', 'utf8'))
  const groups = {}
  const missing = []

  for (const item of catalog.items) {
    const group = (groups[item.kind] ??= { total: 0, documented: 0 })

    group.total += 1

    if (item.docs?.trim()) {
      group.documented += 1
    } else {
      missing.push(item.path)
    }
  }

  const total = catalog.items.length
  const documented = total - missing.length

  report[name] = {
    total,
    documented,
    percent: total ? (documented / total) * 100 : null,
    groups,
    missing,
  }

  console.log(name + ': ' + documented + '/' + total + ' documented')
}

writeFileSync(
  'public/generated/docs-coverage.json',
  JSON.stringify({ version: 1, crates: report }, null, 2),
)
