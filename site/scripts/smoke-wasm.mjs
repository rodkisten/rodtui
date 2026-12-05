import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import init, { run } from '../public/wasm/rodlang_browser.js'

await init({
  module_or_path: await readFile(
    new URL('../public/wasm/rodlang_browser_bg.wasm', import.meta.url),
  ),
})

const pipeline = JSON.parse(run('pad_start(5, "0")', 'rod', '"7"'))
assert.equal(pipeline.ok, true, JSON.stringify(pipeline))
assert.match(pipeline.output, /00007/)

const globals = JSON.parse(run('#derive count = 42', 'rodlang', 'null'))
assert.equal(globals.ok, true, JSON.stringify(globals))
assert.match(globals.output, /42/)

const invalid = JSON.parse(run('#derive =', 'rodlang', 'null'))
assert.equal(invalid.ok, false)
assert.ok(invalid.diagnostics.length)

console.log('RodLang WASM smoke tests passed')
