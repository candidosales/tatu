import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, Outlet, useLocation, useParams, useSearch } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import {
  ago,
  api,
  deploy,
  fetchApps,
  fetchCron,
  fetchEnv,
  fetchGitHub,
  fetchServices,
  fetchVolumes,
  isActive,
  type Service,
} from '../api'
import { t } from '../i18n'
import { DeployKeyForm, githubRepo, WebhookForm } from '../ui/github'
import { LiveLog } from '../ui/LiveLog'
import { Button, Dot, Eye, Input, MASK, SaveCard, Skeleton } from '../ui/kit'
import { DbLogo } from '../ui/database'
import { Version } from '../ui/Version'

export function useApp() {
  const { slug } = useParams({ strict: false }) as { slug: string }
  const { data } = useQuery({
    queryKey: ['apps'],
    queryFn: fetchApps,
    refetchInterval: 5000,
  })
  return { slug, app: data?.find((a) => a.slug === slug) }
}

const down = (s: Service) => s.exit_code !== null || s.state === 'restarting' || s.state === 'dead'

/** The app's services and the one logs and terminal show: the `?service=` in
 * the URL, else a service that is down, else the one on the app's port. */
export function useService() {
  const { slug, app } = useApp()
  const { service: wanted } = useSearch({ strict: false }) as { service?: string }
  const { data: services } = useQuery({
    queryKey: ['services', slug],
    queryFn: () => fetchServices(slug),
    refetchInterval: 5000,
  })
  const service =
    services?.find((s) => s.name === wanted) ??
    services?.find(down) ??
    services?.find((s) => s.port === app?.port) ??
    services?.[0]
  return { slug, services, service }
}

function Services() {
  const { slug, services, service } = useService()
  const path = useLocation().pathname
  const scoped = path.endsWith('/logs') || path.endsWith('/terminal')
  if (!services || services.length < 2) return null
  return (
    <div className="mt-3 flex flex-wrap gap-2">
      {services.map((s) => {
        const on = scoped && s.name === service?.name
        const dot = down(s) ? 'bg-bad' : s.state === 'running' ? 'bg-ok' : 'bg-line'
        return (
          <Link
            key={s.name}
            to={path.endsWith('/terminal') ? '/apps/$slug/terminal' : '/apps/$slug/logs'}
            params={{ slug }}
            search={{ service: s.name }}
            className={`inline-flex items-center gap-1.5 h-7 px-2.5 rounded-lg text-xs ${
              on ? 'bg-ink text-sand' : 'bg-white ring-1 ring-line hover:ring-ink'
            }`}
          >
            <span className={`size-2 rounded-full ${dot}`} />
            {s.name}
            {s.exit_code !== null ? (
              <span className={`font-mono ${on ? 'opacity-70' : 'text-bad'}`}>
                exit {s.exit_code}
              </span>
            ) : (
              s.port && <span className="font-mono opacity-70">:{s.port}</span>
            )}
          </Link>
        )
      })}
    </div>
  )
}

/** On a phone the tabs scroll sideways; a deep link starts with its tab in view. */
const reveal = (nav: HTMLElement | null) =>
  nav?.querySelector('[aria-current=page]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' })

export function AppPage() {
  const { slug, app } = useApp()
  const { services } = useService()
  const { service } = useSearch({ strict: false }) as { service?: string }
  const queryClient = useQueryClient()
  const run = useMutation({
    mutationFn: () => deploy(slug),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['apps'] }),
  })
  // Each tab's data is in hand before its first click, so no tab opens on a skeleton.
  // Only after the app lands: the browser opens few connections per host, and a tab's
  // code clicked during the first load must not queue behind these.
  // Only tabs on screen: a database has no cron, an app with no mounts no volumes.
  const landed = app !== undefined
  const cron = landed && !app.database
  const volumes = services?.some((s) => s.mounts) ?? false
  useEffect(() => {
    if (!landed) return
    void queryClient.prefetchQuery({ queryKey: ['env', slug], queryFn: () => fetchEnv(slug) })
    if (cron)
      void queryClient.prefetchQuery({ queryKey: ['cron', slug], queryFn: () => fetchCron(slug) })
    if (volumes)
      void queryClient.prefetchQuery({
        queryKey: ['volumes', slug],
        queryFn: () => fetchVolumes(slug),
      })
  }, [slug, landed, cron, volumes, queryClient])
  const active = app?.deployments[0] && isActive(app.deployments[0].status)
  // Phone: tabs in a row that scrolls sideways. Wider: a fixed column on the left.
  const tab =
    'shrink-0 pb-3 pointer-coarse:pt-2.5 border-b-2 border-transparent hover:text-ink md:border-0 md:px-2.5 md:py-1.5 md:rounded-lg'
  const on = { className: 'text-ink font-medium !border-ink md:bg-white' }
  const remove = (
    <Link to="/apps/$slug/delete" params={{ slug }} className="lowercase text-bad hover:opacity-70">
      {t.app.deleteApp}
    </Link>
  )

  return (
    // The footer sits at the window's bottom, and below the tallest usual tab (variables),
    // so switching tabs doesn't move it.
    <div className="max-w-3xl md:max-w-5xl mx-auto py-10 px-6 min-h-dvh flex flex-col md:grid md:grid-cols-[10rem_minmax(0,1fr)] md:gap-8">
      <aside className="md:sticky md:top-10 md:self-start">
        <Link to="/" className="md:flex md:items-center md:h-10 text-xs text-muted hover:text-ink">
          {t.nav.back}
        </Link>
        <div className="mt-3 md:mt-4 flex items-center gap-3">
          {app?.source.kind === 'template' && <DbLogo id={app.source.name} />}
          <h1 className="font-display tracking-tight text-3xl md:text-xl font-bold wrap-anywhere">
            {slug}
          </h1>
        </div>
        <p className="mt-1 h-4 text-xs text-muted truncate">
          {app?.database ? `${app.database.name} ${app.database.version}` : app?.branch}
        </p>
        <nav
          ref={reveal}
          className="mt-6 flex gap-5 md:flex-col md:gap-0.5 md:-mx-2.5 text-muted overflow-x-auto [scrollbar-width:none] shadow-[inset_0_-1px_var(--color-line)] md:shadow-none"
        >
          {app?.database && (
            <Link to="/apps/$slug/connection" params={{ slug }} className={tab} activeProps={on}>
              {t.db.tab}
            </Link>
          )}
          <Link
            to="/apps/$slug"
            params={{ slug }}
            activeOptions={{ exact: true }}
            className={tab}
            activeProps={on}
          >
            {t.app.tabs.deploys}
          </Link>
          <Link
            to="/apps/$slug/logs"
            params={{ slug }}
            search={{ service }}
            className={tab}
            activeProps={on}
          >
            {t.app.tabs.logs}
          </Link>
          <Link
            to="/apps/$slug/terminal"
            params={{ slug }}
            search={{ service }}
            className={tab}
            activeProps={on}
          >
            {t.app.tabs.terminal}
          </Link>
          <Link to="/apps/$slug/variables" params={{ slug }} className={tab} activeProps={on}>
            {t.app.tabs.env}
          </Link>
          {!app?.database && (
            <>
              <Link to="/apps/$slug/domain" params={{ slug }} className={tab} activeProps={on}>
                {t.app.tabs.domain}
              </Link>
              <Link to="/apps/$slug/cron" params={{ slug }} className={tab} activeProps={on}>
                {t.app.tabs.cron}
              </Link>
              <Link to="/apps/$slug/github" params={{ slug }} className={tab} activeProps={on}>
                {app?.source.kind === 'gitlab' ? 'gitlab' : t.app.tabs.github}
              </Link>
            </>
          )}
          {/* Last, so arriving with the services moves no other tab. */}
          {volumes && (
            <Link to="/apps/$slug/volumes" params={{ slug }} className={tab} activeProps={on}>
              {t.app.tabs.volumes}
            </Link>
          )}
        </nav>
        <div className="hidden md:block mt-8">{remove}</div>
      </aside>
      <main className="mt-6 md:mt-0 flex-1 flex flex-col">
        <div className="flex items-center gap-4 h-10">
          <span className="flex-1 min-w-0 truncate font-mono text-xs text-muted">
            {app?.domain && !app.database && (
              <a
                href={`${app.https ? 'https' : 'http'}://${app.domain}`}
                target="_blank"
                rel="noreferrer"
                title={app.domain}
                className="hover:text-ink hover:underline"
              >
                {app.domain}
              </a>
            )}
          </span>
          <Button disabled={!!active || run.isPending} onClick={() => run.mutate()}>
            {t.app.deploy}
          </Button>
        </div>
        <Services />
        <div className="mt-4 flex-1 min-h-136">
          <Outlet />
        </div>
        <div className="mt-10 pt-4 border-t border-line flex">
          <span className="md:hidden text-xs">{remove}</span>
          <Version className="ms-auto" />
        </div>
      </main>
    </div>
  )
}

export function Deploys() {
  const { app } = useApp()
  const [picked, setPicked] = useState<number>()
  // The log box's own size while the app loads, so the list doesn't land under it later.
  if (!app)
    return (
      <div className="space-y-4">
        <div className="h-[28rem] rounded-xl bg-term" />
        <Skeleton />
      </div>
    )
  if (app.deployments.length === 0) return <p className="text-muted">{t.app.noDeploys}</p>
  const shown = picked ?? app.deployments[0].id

  return (
    <div className="space-y-4">
      <LiveLog url={`/api/deployments/${shown}/log`} className="h-[28rem]" />
      <ul className="rounded-2xl bg-white/60 ring-1 ring-line divide-y divide-line">
        {app.deployments.map((d) => (
          <li key={d.id}>
            <button
              onClick={() => setPicked(d.id)}
              className={`w-full px-5 py-3 flex items-center gap-3 text-start cursor-pointer hover:bg-white ${d.id === shown ? 'bg-white' : ''}`}
            >
              <Dot status={d.status} />
              <span className="font-medium">#{d.id}</span>
              <span className="text-muted">{d.trigger}</span>
              <span className="font-mono text-xs text-muted">{d.commit?.slice(0, 7)}</span>
              <span className="ms-auto text-xs text-muted">{ago(d.created_at)}</span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  )
}

export function Env() {
  const { slug } = useApp()
  const queryClient = useQueryClient()
  const { data, error } = useQuery({
    queryKey: ['env', slug],
    queryFn: () => fetchEnv(slug),
  })
  const [draft, setDraft] = useState<string>()
  const value = draft ?? data ?? ''
  const save = useMutation({
    mutationFn: async (andDeploy: boolean) => {
      await api(`/api/apps/${slug}/env`, {
        method: 'PUT',
        headers: { 'Content-Type': 'text/plain' },
        body: value,
      })
      if (andDeploy) await deploy(slug)
    },
    onSuccess: () => {
      setDraft(undefined)
      void queryClient.invalidateQueries({ queryKey: ['env', slug] })
      void queryClient.invalidateQueries({ queryKey: ['apps'] })
    },
  })

  const [shown, setShown] = useState(false)
  const dirty = draft !== undefined && draft !== data
  const lines = value.split('\n').filter((l) => l.trim())

  return (
    <SaveCard
      dirty={dirty}
      onDiscard={() => setDraft(undefined)}
      error={error ?? save.error}
      head={<span className="text-xs text-muted">{t.app.envCount(lines.length)}</span>}
      tools={<Eye open={shown} onClick={() => setShown(!shown)} />}
      done={
        save.isSuccess &&
        (save.variables ? (
          <>
            <span className="font-medium">{t.kit.deployStarted}</span>
            <Link
              to="/apps/$slug"
              params={{ slug }}
              className="px-4 py-1.5 rounded-full ring-1 ring-edge text-xs hover:bg-sand"
            >
              {t.kit.viewDeploy} →
            </Link>
          </>
        ) : (
          <span className="font-medium">{t.kit.saved}</span>
        ))
      }
      actions={
        <>
          <Button ghost disabled={save.isPending} onClick={() => save.mutate(false)}>
            {t.kit.save}
          </Button>
          <Button disabled={save.isPending} onClick={() => save.mutate(true)}>
            {t.app.saveAndDeploy}
          </Button>
        </>
      }
    >
      <textarea
        value={
          shown
            ? value
            : value
                .split('\n')
                .map((l) => {
                  const eq = l.indexOf('=')
                  return l.trimStart().startsWith('#') || eq < 0 ? l : `${l.slice(0, eq)}=${MASK}`
                })
                .join('\n')
        }
        onChange={(e) => setDraft(e.target.value)}
        onClick={() => setShown(true)}
        // A draft typed before the file loads would replace the whole file on save.
        readOnly={!shown || data === undefined}
        spellCheck={false}
        rows={14}
        placeholder={t.app.envPlaceholder}
        className={`w-full font-mono text-xs leading-7 p-4 rounded-xl bg-term text-term-text outline-none ${shown ? '' : 'cursor-pointer'}`}
      />
    </SaveCard>
  )
}

type DomainBody = {
  domain: string | null
  port: number | null
  https: boolean
}

export function Domain() {
  const { slug, app } = useApp()
  const queryClient = useQueryClient()
  const [draft, setDraft] = useState<{
    domain: string
    port: string
    https: boolean
  }>()
  const save = useMutation({
    mutationFn: (body: DomainBody) =>
      api(`/api/apps/${slug}/domain`, {
        method: 'PUT',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
      }),
    onSuccess: () => {
      setDraft(undefined)
      void queryClient.invalidateQueries({ queryKey: ['apps'] })
    },
  })
  if (!app) return <Skeleton />
  const form = draft ?? {
    domain: app.domain ?? '',
    port: app.port?.toString() ?? '',
    https: app.https,
  }
  const edit = (patch: Partial<typeof form>) => setDraft({ ...form, ...patch })
  const domain = form.domain.trim().toLowerCase()

  return (
    <form
      onSubmit={(e) => {
        e.preventDefault()
        save.mutate({
          domain,
          port: Number(form.port) || null,
          https: form.https,
        })
      }}
    >
      <SaveCard
        dirty={!!draft}
        onDiscard={() => setDraft(undefined)}
        error={save.error}
        done={save.isSuccess && <span className="font-medium">{t.kit.saved}</span>}
        head={<span className="font-mono text-xs">{app.domain ?? t.kit.none}</span>}
        tools={
          app.domain && (
            <Button
              ghost
              type="button"
              disabled={save.isPending}
              onClick={() => save.mutate({ domain: null, port: null, https: form.https })}
            >
              {t.app.removeDomain}
            </Button>
          )
        }
        actions={
          <Button type="submit" disabled={save.isPending || !domain}>
            {t.kit.save}
          </Button>
        }
      >
        <div className="grid grid-cols-[1fr_8rem] gap-3">
          <label className="block text-xs text-muted">
            {t.app.domain}
            <Input
              className="mt-1 font-mono text-xs text-ink"
              placeholder={t.app.domainPlaceholder}
              value={form.domain}
              onChange={(e) => edit({ domain: e.target.value })}
            />
          </label>
          <label className="block text-xs text-muted">
            {t.app.localPort}
            <Input
              className="mt-1 font-mono text-xs text-ink"
              inputMode="numeric"
              placeholder="8080"
              value={form.port}
              onChange={(e) => edit({ port: e.target.value })}
            />
          </label>
        </div>
        <label className="mt-4 flex items-center gap-3 w-fit cursor-pointer">
          <input
            type="checkbox"
            className="peer sr-only"
            checked={form.https}
            onChange={(e) => edit({ https: e.target.checked })}
          />
          <span className="w-9 h-5 rounded-full bg-line peer-checked:bg-ok peer-focus-visible:ring-2 ring-ink relative after:absolute after:top-0.5 after:inset-s-0.5 peer-checked:after:inset-s-4.5 after:size-4 after:rounded-full after:bg-white after:transition-all" />
          {t.app.autoHttps}
        </label>
        {domain && form.port && (
          <pre className="mt-6 font-mono text-xs leading-6 p-4 rounded-xl bg-term text-term-text">
            {`${form.https ? '' : 'http://'}${domain} {\n  reverse_proxy 127.0.0.1:${form.port}\n}`}
          </pre>
        )}
      </SaveCard>
    </form>
  )
}

export function GitHub() {
  const { app } = useApp()
  const queryClient = useQueryClient()
  const { data: gh } = useQuery({ queryKey: ['github'], queryFn: fetchGitHub })
  const migrate = useMutation({
    mutationFn: () => api(`/api/apps/${app!.slug}/github`, { method: 'POST' }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['apps'] }),
  })
  if (!app) return <Skeleton />
  if (app.source.kind === 'github' || app.source.kind === 'gitlab') {
    const { repo } = app.source
    const push = app.deployments.find((d) => d.trigger === 'push')
    return (
      <section className="rounded-2xl bg-white ring-1 ring-line px-5 divide-y divide-line">
        <Line label={t.app.repository}>
          <a
            href={app.repo_url.replace(/\.git$/, '')}
            target="_blank"
            rel="noreferrer"
            className="font-mono underline underline-offset-4 decoration-line hover:decoration-ink"
          >
            {repo} ↗
          </a>
        </Line>
        <Line label={t.app.branch}>
          <span className="font-mono">{app.branch}</span>
        </Line>
        <Line label={t.app.lastPush}>{push ? ago(push.created_at) : '—'}</Line>
      </section>
    )
  }
  return (
    <div className="space-y-4">
      {gh?.connected && githubRepo(app.repo_url) && (
        <div className="rounded-2xl bg-white ring-2 ring-run px-5 py-4 flex items-center gap-4">
          <span className="flex-1 font-medium">{t.app.migrate}</span>
          {migrate.error && <span className="text-xs text-bad">{migrate.error.message}</span>}
          <Button disabled={migrate.isPending} onClick={() => migrate.mutate()}>
            {t.app.migrateButton}
          </Button>
        </div>
      )}
      <DeployKeyForm app={app} />
      <WebhookForm app={app} />
    </div>
  )
}

const Line = ({ label, children }: { label: string; children: React.ReactNode }) => (
  <div className="grid grid-cols-[8.5rem_1fr] gap-4 items-center py-3 text-sm">
    <span className="text-xs text-muted">{label}</span>
    <div>{children}</div>
  </div>
)

export function Logs() {
  const { slug, services, service } = useService()
  if (!services) return null
  const url = `/api/apps/${slug}/logs${service ? `?service=${encodeURIComponent(service.name)}` : ''}`
  return <LiveLog key={url} url={url} toolbar fill />
}
