import { execFileSync } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const target = join('..', 'target', 'docgen')
const packages = ['rodtui', 'rodlang']

{
  mkdirSync('public/generated', { recursive: true })

  for (const name of packages) {
    execFileSync(
      'cargo',
      [
        '+nightly-2026-12-09',
        'rustdoc',
        '--manifest-path',
        '../Cargo.toml',
        '--target-dir',
        target,
        '-p',
        name,
        '--lib',
        '--',
        '-Z',
        'unstable-options',
        '--output-format',
        'json',
      ],
      { stdio: 'inherit' },
    )

    const source = JSON.parse(readFileSync(join(target, 'doc', name + '.json'), 'utf8'))

    if (!source.index || !source.paths || !Number.isInteger(source.format_version)) {
      throw new Error('Unsupported rustdoc JSON for ' + name)
    }

    const items = Object.entries(source.paths)
      .filter(([, path]) => path.crate_id === 0)
      .flatMap(([id, path]) => {
        const item = source.index[id]

        if (!item) return []

        return [
          {
            id,
            path: path.path.join('::'),
            kind: path.kind,
            docs: item.docs ?? null,
            span: item.span ?? null,
            definition: item.inner,
          },
        ]
      })
      .sort((a, b) => a.path.localeCompare(b.path, 'en'))

    if (!items.length) throw new Error('Empty public API for ' + name)

    writeFileSync(
      'public/generated/' + name + '-api.json',
      JSON.stringify(
        {
          version: 1,
          rustdocVersion: source.format_version,
          items,
          index: source.index,
          paths: source.paths,
        },
        null,
        2,
      ),
    )
  }
}
