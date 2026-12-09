import { createFileRoute } from '@tanstack/react-router'
import { useEffect, useState } from 'react'

export const Route = createFileRoute('/coverage')({ component: Coverage })

type Counts = { total: number; documented: number }

type Crate = Counts & { percent: number | null; groups: Record<string, Counts>; missing: string[] }

type Report = { version: number; crates: Record<string, Crate> }

function Coverage() {
  const [report, setReport] = useState<Report | null>(null)
  const [error, setError] = useState('')
  const [query, setQuery] = useState('')
  const [filter, setFilter] = useState('all')

  useEffect(() => {
    const controller = new AbortController()
    fetch('/generated/docs-coverage.json', { signal: controller.signal })
      .then((response) => {
        if (!response.ok) throw new Error('Coverage report unavailable')

        return response.json() as Promise<Report>
      })
      .then(setReport)
      .catch((cause: unknown) => {
        if (!controller.signal.aborted) setError(String(cause))
      })

    return () => controller.abort()
  }, [])

  return (
    <main className="mx-auto max-w-5xl space-y-6 p-6">
      <a href="/docs" className="text-sm underline">
        Documentation
      </a>
      <h1 className="text-3xl font-semibold">API documentation coverage</h1>
      <p className="text-sm opacity-70">Public catalog symbols with non-empty Rustdoc comments.</p>
      {error && <p role="alert">{error}</p>}
      {!report && !error && <p role="status">Loading coverage…</p>}
      {report && (
        <>
          <div className="flex flex-wrap gap-3">
            <select
              aria-label="Crate"
              value={filter}
              onChange={(event) => setFilter(event.target.value)}
              className="rounded border bg-transparent p-2"
            >
              <option value="all">All crates</option>
              {Object.keys(report.crates).map((name) => (
                <option key={name}>{name}</option>
              ))}
            </select>
            <input
              aria-label="Search undocumented symbols"
              placeholder="Search symbols"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              className="rounded border bg-transparent p-2"
            />
          </div>
          {Object.entries(report.crates)
            .filter(([name]) => filter === 'all' || filter === name)
            .map(([name, crate]) => (
              <section key={name} className="space-y-4 rounded-xl border p-4">
                <h2 className="text-xl font-semibold">{name}</h2>
                <p className="text-3xl tabular-nums">
                  {crate.percent === null ? 'N/A' : crate.percent.toFixed(1) + '%'}
                </p>
                <progress
                  className="w-full"
                  max={Math.max(crate.total, 1)}
                  value={crate.documented}
                  aria-label={name + ' coverage'}
                />
                <p>
                  {crate.documented} / {crate.total} documented
                </p>
                <a className="underline" href={'/docs/' + name + '-api'}>
                  API reference
                </a>
                <div className="grid gap-2 sm:grid-cols-2">
                  {Object.entries(crate.groups).map(([kind, counts]) => (
                    <div key={kind} className="flex justify-between rounded border p-2">
                      <span>{kind}</span>
                      <span className="tabular-nums">
                        {counts.documented}/{counts.total}
                      </span>
                    </div>
                  ))}
                </div>
                <details>
                  <summary className="cursor-pointer">
                    Undocumented symbols ({crate.missing.length})
                  </summary>
                  <ul className="mt-2 space-y-1 break-all font-mono text-xs">
                    {crate.missing
                      .filter((symbol) => symbol.toLowerCase().includes(query.toLowerCase()))
                      .map((symbol) => (
                        <li key={symbol}>{symbol}</li>
                      ))}
                  </ul>
                </details>
              </section>
            ))}
        </>
      )}
    </main>
  )
}
