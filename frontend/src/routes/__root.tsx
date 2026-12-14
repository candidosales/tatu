import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { ClientOnly, createRootRoute, HeadContent, Outlet, Scripts } from '@tanstack/react-router'
import { lazy, type ReactNode } from 'react'
import css from '../index.css?url'

const queryClient = new QueryClient()
// i18n reads `localStorage` on load, and the shell renders in Node at build
// time, so nothing that imports it may load outside the browser.
const Palette = lazy(() => import('../ui/Palette').then((m) => ({ default: m.Palette })))

export const Route = createRootRoute({
  head: () => ({
    meta: [
      { charSet: 'utf-8' },
      { name: 'viewport', content: 'width=device-width, initial-scale=1.0' },
      { title: 'tatu' },
    ],
    links: [
      { rel: 'stylesheet', href: css },
      { rel: 'icon', href: '/favicon.ico?v=2', sizes: 'any' },
      { rel: 'apple-touch-icon', href: '/apple-touch-icon.png' },
    ],
  }),
  shellComponent: Shell,
  component: () => (
    <QueryClientProvider client={queryClient}>
      <Outlet />
      <ClientOnly>
        <Palette />
      </ClientOnly>
    </QueryClientProvider>
  ),
})

function Shell({ children }: { children: ReactNode }) {
  return (
    <html lang="pt-BR">
      <head>
        <HeadContent />
      </head>
      <body>
        {children}
        <Scripts />
      </body>
    </html>
  )
}
