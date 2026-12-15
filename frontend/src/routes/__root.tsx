import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { ClientOnly, createRootRoute, HeadContent, Outlet, Scripts } from '@tanstack/react-router'
import { lazy, type ReactNode } from 'react'
import bricolage from '../fonts/bricolage-grotesque-core-wght-normal.woff2?url'
import geist from '../fonts/geist-core-wght-normal.woff2?url'
import geistMono from '../fonts/geist-mono-core-wght-normal.woff2?url'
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
      // Core subsets from fonts/build.py: every screen uses all three.
      ...[bricolage, geist, geistMono].map((href) => ({
        rel: 'preload',
        href,
        as: 'font',
        type: 'font/woff2',
        crossOrigin: 'anonymous' as const,
      })),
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
        <AskHost />
        <VersionFooter />
      </ClientOnly>
    </QueryClientProvider>
  ),
})

const AskHost = lazy(() => import('../ui/kit').then((m) => ({ default: m.AskHost })))
const VersionFooter = lazy(() =>
  import('../ui/VersionFooter').then((m) => ({ default: m.VersionFooter })),
)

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
