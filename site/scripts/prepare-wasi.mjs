import { readFile, writeFile } from 'node:fs/promises'

const directory = new URL('../public/wasm/', import.meta.url)
const bindings = new URL('rodlang_browser.js', directory)
const source = await readFile(bindings, 'utf8')
const binary = await readFile(new URL('rodlang_browser_bg.wasm', directory))
const module = await WebAssembly.compile(binary)
const imports = WebAssembly.Module.imports(module).filter(
  (entry) => entry.module === 'wasi_snapshot_preview1',
)

if (imports.length) {
  const names = imports.map((entry) => entry.name)
  console.log('WASI imports:', names.join(', '))
  const shim =
    `let memory\nexport function bindMemory(value) { memory = value }\nconst unavailable = () => 52\nconst functions = {\n  proc_exit(code) { throw new Error('WASI process exit: ' + code) },\n  fd_write() { return 8 },\n  fd_read() { return 8 },\n  fd_close() { return 8 },\n  fd_seek() { return 8 },\n  fd_fdstat_get() { return 8 },\n  environ_sizes_get(count, size) { const view = new DataView(memory.buffer); view.setUint32(count, 0, true); view.setUint32(size, 0, true); return 0 },\n  environ_get() { return 0 },\n  clock_time_get(id, precision, pointer) { new DataView(memory.buffer).setBigUint64(pointer, BigInt(Date.now()) * 1000000n, true); return 0 },\n  random_get(pointer, length) { const bytes = new Uint8Array(memory.buffer, pointer, length); for (let i = 0; i < length; i += 65536) crypto.getRandomValues(bytes.subarray(i, i + 65536)); return 0 }\n}\n` +
    names
      .map((name) => `export const ${name} = functions[${JSON.stringify(name)}] ?? unavailable`)
      .join('\n') +
    '\n'
  await writeFile(new URL('wasi-shim.js', directory), shim)
  const patched = source.replace(
    /\bfrom\s+(['"])wasi_snapshot_preview1\1/g,
    "from './wasi-shim.js'",
  )

  if (patched === source) throw new Error('WASI import not found in generated bindings')
  const marker = /wasm = instance\.exports;/

  if (!marker.test(patched)) throw new Error('Cannot locate wasm-bindgen memory initialization')
  await writeFile(
    bindings,
    "import { bindMemory } from './wasi-shim.js';\n" +
      patched.replace(marker, '$&\n    bindMemory(wasm.memory);'),
  )
}
