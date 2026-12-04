import { createFileRoute } from '@tanstack/react-router'
import { useEffect, useRef, useState } from 'react'
import { EditorView, basicSetup } from 'codemirror'
import { Terminal } from '@xterm/xterm'

export const Route = createFileRoute('/playground')({ component: Playground })

type Mode = 'rodlang' | 'rod' | 'rodtui'

const examples: Record<Mode, string> = {
  rodlang: '#derive count = 42',
  rod: 'pad_start(5, "0")',
  rodtui: '#layout Demo { text "Hi" }\n#main Demo',
}

function Playground() {
  const [mode, setMode] = useState<Mode>('rodlang'),
    [input, setInput] = useState('"7"'),
    [busy, setBusy] = useState(false),
    [ast, setAst] = useState('')
  const editorHost = useRef<HTMLDivElement>(null),
    terminalHost = useRef<HTMLDivElement>(null),
    editor = useRef<EditorView | null>(null),
    terminal = useRef<Terminal | null>(null),
    worker = useRef<Worker | null>(null)
  useEffect(() => {
    if (!editorHost.current || !terminalHost.current) return
    const e = new EditorView({
      doc: examples.rodlang,
      extensions: [basicSetup],
      parent: editorHost.current,
    })
    const t = new Terminal({ convertEol: true, disableStdin: true, cols: 60, rows: 12 })
    t.open(terminalHost.current)
    editor.current = e
    terminal.current = t

    return () => {
      e.destroy()
      t.dispose()
      worker.current?.terminate()
    }
  }, [])

  function change(next: Mode) {
    setMode(next)
    const e = editor.current

    if (e) e.dispatch({ changes: { from: 0, to: e.state.doc.length, insert: examples[next] } })
  }

  function run() {
    if (!editor.current || !terminal.current) return
    worker.current?.terminate()
    const w = new Worker(new URL('../runtime.worker.ts', import.meta.url), { type: 'module' })
    worker.current = w
    setBusy(true)
    terminal.current.clear()
    const finish = () => {
      clearTimeout(timer)
      w.terminate()
      setBusy(false)
    }

    const timer = setTimeout(() => {
      terminal.current?.writeln('Execution timed out')
      finish()
    }, 5000)
    w.onmessage = (event) => {
      const r = event.data
      terminal.current?.writeln(r.output ?? r.error ?? JSON.stringify(r.diagnostics, null, 2))
      setAst(r.ast ?? '')
      finish()
    }

    w.onerror = () => {
      terminal.current?.writeln('Browser runtime unavailable')
      finish()
    }

    w.postMessage({ source: editor.current.state.doc.toString(), mode, input })
  }

  return (
    <main className="mx-auto max-w-6xl space-y-4 p-4">
      <h1 className="text-3xl font-bold">Playground</h1>
      <div className="flex flex-wrap gap-2">
        {(['rodlang', 'rod', 'rodtui'] as const).map((m) => (
          <button
            key={m}
            onClick={() => change(m)}
            disabled={busy}
            className={'rounded border px-3 py-2 ' + (mode === m ? 'bg-fd-muted' : '')}
          >
            {m}
          </button>
        ))}
        <button
          disabled={busy}
          onClick={run}
          className="rounded bg-fd-primary px-4 py-2 text-fd-primary-foreground"
        >
          {busy ? 'Running…' : 'Run'}
        </button>
      </div>
      <div className="grid gap-4 lg:grid-cols-2">
        <div ref={editorHost} className="min-w-0 overflow-auto rounded border" />
        <div ref={terminalHost} className="min-w-0 overflow-auto rounded bg-black p-2" />
      </div>
      {mode === 'rod' && (
        <label className="block">
          JSON input
          <textarea
            value={input}
            onChange={(e) => setInput(e.target.value)}
            className="block w-full rounded border p-2 font-mono"
          />
        </label>
      )}
      <details>
        <summary>Syntax tree</summary>
        <pre className="overflow-auto">{ast}</pre>
      </details>
    </main>
  )
}
