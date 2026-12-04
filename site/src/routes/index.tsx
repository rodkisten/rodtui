import { createFileRoute, Link } from '@tanstack/react-router'

export const Route = createFileRoute('/')({ component: Home })

function Home() {
  return (
    <main className="mx-auto max-w-4xl p-8">
      <p className="text-sm text-fd-muted-foreground">ROD / DOCUMENTATION</p>
      <h1 className="mt-6 text-5xl font-bold">Build for the terminal.</h1>
      <p className="my-6 text-lg">RodTUI, RodLang and structured data pipelines.</p>
      <Link
        to="/playground"
        className="rounded-lg bg-fd-primary px-4 py-2 text-fd-primary-foreground"
      >
        Open playground
      </Link>
    </main>
  )
}
