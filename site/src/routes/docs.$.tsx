import { createFileRoute, notFound } from '@tanstack/react-router'
import { DocsPage, DocsBody, DocsTitle, DocsDescription } from 'fumadocs-ui/page'
import { DocsLayout } from 'fumadocs-ui/layouts/docs'
import { loader } from 'fumadocs-core/source'
import { docs } from '../../.source/server'

const source = loader({ baseUrl: '/tui/docs', source: docs.toFumadocsSource() })

export const Route = createFileRoute('/docs/$')({
  loader: ({ params }) => {
    const page = source.getPage(params._splat?.split('/').filter(Boolean))

    if (!page) throw notFound()

    return { slugs: page.slugs }
  },
  component: Page,
})

function Page() {
  const { slugs } = Route.useLoaderData()
  const page = source.getPage(slugs)

  if (!page) return null
  const Body = page.data.body

  return (
    <DocsLayout tree={source.pageTree} nav={{ title: 'Rod' }}>
      <DocsPage toc={page.data.toc}>
        <DocsTitle>{page.data.title}</DocsTitle>
        <DocsDescription>{page.data.description}</DocsDescription>
        <DocsBody>
          <Body />
        </DocsBody>
      </DocsPage>
    </DocsLayout>
  )
}
