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

const cli = JSON.parse(
  execFileSync(
    'cargo',
    ['run', '--quiet', '--manifest-path', '../Cargo.toml', '--example', 'cli_catalog'],
    { encoding: 'utf8' },
  ),
)
writeFileSync('public/generated/cli.json', JSON.stringify(cli, null, 2))

// Escape metadata so it cannot become executable MDX.
const escape = (value) =>
  String(value ?? '').replace(/[&<>{}]/g, (char) => '&#' + char.charCodeAt(0) + ';')

function renderCommand(command, output) {
  output.push(
    '## ' + escape(command.path.join(' ')),
    '',
    escape(command.long_about || command.about),
    '',
  )

  for (const arg of command.arguments) {
    const names = [arg.short && '-' + arg.short, arg.long && '--' + arg.long].filter(Boolean)
    output.push(
      '### ' + escape(names.join(', ') || arg.id),
      '',
      escape(arg.long_help || arg.help),
      '',
    )
    output.push('- Required: ' + (arg.required ? 'yes' : 'no'))

    if (arg.defaults.length) output.push('- Defaults: ' + escape(arg.defaults.join(', ')))

    if (arg.possible_values.length)
      output.push('- Allowed values: ' + escape(arg.possible_values.join(', ')))
    output.push('')
  }

  for (const child of command.commands) renderCommand(child, output)
}

const cliLines = [
  '---',
  'title: CLI reference',
  'description: Generated from the public Clap command tree.',
  '---',
  '',
]
renderCommand(cli.command, cliLines)
writeFileSync('content/docs/cli-reference.mdx', cliLines.join('\n'))
