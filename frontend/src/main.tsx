import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import {
  createRootRoute,
  createRoute,
  createRouter,
  Outlet,
  RouterProvider,
} from '@tanstack/react-router'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './index.css'
import { AppPage, Deploys, Domain, Env, GitHub, Logs } from './pages/AppPage'
import { Apps } from './pages/Apps'
import { Cron } from './pages/Cron'
import { DeleteApp } from './pages/DeleteApp'
import { Login } from './pages/Login'
import { Account } from './pages/Account'
import { NewApp } from './pages/NewApp'
import { Server } from './pages/Server'
import { Alerts } from './pages/Alerts'
import { Terminal } from './pages/Terminal'
import { Connection } from './ui/database'
import { Palette } from './ui/Palette'

const root = createRootRoute({
  component: () => (
    <>
      <Outlet />
      <Palette />
    </>
  ),
})
const app = createRoute({
  getParentRoute: () => root,
  path: '/apps/$slug',
  component: AppPage,
  validateSearch: (s: Record<string, unknown>): { service?: string } =>
    typeof s.service === 'string' ? { service: s.service } : {},
})
const routeTree = root.addChildren([
  createRoute({ getParentRoute: () => root, path: '/', component: Apps }),
  createRoute({ getParentRoute: () => root, path: '/login', component: Login }),
  createRoute({ getParentRoute: () => root, path: '/new', component: NewApp }),
  createRoute({ getParentRoute: () => root, path: '/server', component: Server }),
  createRoute({ getParentRoute: () => root, path: '/server/alerts', component: Alerts }),
  createRoute({ getParentRoute: () => root, path: '/account', component: Account }),
  createRoute({ getParentRoute: () => root, path: '/apps/$slug/delete', component: DeleteApp }),
  app.addChildren([
    createRoute({ getParentRoute: () => app, path: '/', component: Deploys }),
    createRoute({ getParentRoute: () => app, path: '/logs', component: Logs }),
    createRoute({ getParentRoute: () => app, path: '/terminal', component: Terminal }),
    createRoute({
      getParentRoute: () => app,
      path: '/variables',
      component: Env,
    }),
    createRoute({
      getParentRoute: () => app,
      path: '/domain',
      component: Domain,
    }),
    createRoute({ getParentRoute: () => app, path: '/cron', component: Cron }),
    createRoute({ getParentRoute: () => app, path: '/connection', component: Connection }),
    createRoute({
      getParentRoute: () => app,
      path: '/github',
      component: GitHub,
    }),
  ]),
])
const router = createRouter({ routeTree })

declare module '@tanstack/react-router' {
  interface Register {
    router: typeof router
  }
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <QueryClientProvider client={new QueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>
  </StrictMode>,
)
