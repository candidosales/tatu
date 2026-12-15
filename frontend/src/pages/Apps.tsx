import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { useEffect, useRef, useState } from 'react'
import { ago, api, deploy, fetchApps, isActive, type App, type Check } from '../api'
import { t } from '../i18n'
import { LangMenu } from '../ui/LangMenu'
import { mac, openPalette } from '../ui/Palette'
import { LiveLog } from '../ui/LiveLog'
import { FirstApp } from './NewApp'
import { Button, Copy, Dot, Skeleton, Square } from '../ui/kit'
import { DbLogo, NewDatabase } from '../ui/database'
import { Version } from '../ui/Version'

export function Apps() {
  const navigate = useNavigate()
  const { data: apps } = useQuery({
    queryKey: ['apps'],
    queryFn: fetchApps,
    refetchInterval: 5000,
  })
  const [newDb, setNewDb] = useState(false)

  async function signOut() {
    await api('/api/session', { method: 'DELETE' })
    void navigate({ to: '/login' })
  }

  return (
    <div className="max-w-3xl mx-auto py-10 px-6">
      <header className="flex items-baseline mb-8">
        <h1 className="font-display tracking-tight text-3xl font-bold">tatu</h1>
        <Link to="/server" className="ms-auto text-muted text-xs hover:text-ink">
          {t.nav.server}
        </Link>
        <Link to="/account" className="ms-4 text-muted text-xs hover:text-ink">
          {t.nav.account}
        </Link>
        <button onClick={signOut} className="ms-4 text-muted text-xs cursor-pointer hover:text-ink">
          {t.nav.signOut}
        </button>
        <button
          type="button"
          onClick={openPalette}
          aria-label={t.palette.open}
          className="ms-4 text-muted text-xs cursor-pointer hover:text-ink pointer-coarse:hidden"
        >
          {mac ? '⌘K' : 'Ctrl K'}
        </button>
        <span className="ms-4">
          <LangMenu />
        </span>
      </header>
      <Server />
      {!apps ? (
        <Skeleton />
      ) : apps.length === 0 ? (
        <FirstApp />
      ) : (
        <div className="space-y-3">
          {apps.map((app) => (
            <AppCard key={app.slug} app={app} />
          ))}
          <div className="grid grid-cols-2 gap-3">
            <Link to="/new" className={dashed}>
              {t.apps.newApp}
            </Link>
            <button
              type="button"
              onClick={() => setNewDb(!newDb)}
              className={`${dashed} cursor-pointer ${newDb ? 'text-ink border-ink' : ''}`}
            >
              {t.db.newDb}
            </button>
          </div>
          {newDb && <NewDatabase />}
        </div>
      )}
      <ServerLine />
    </div>
  )
}

const dashed =
  'block text-center rounded-2xl border border-dashed border-edge p-4 text-muted hover:text-ink'

function AppCard({ app }: { app: App }) {
  const queryClient = useQueryClient()
  const last = app.deployments[0]
  const active = last && isActive(last.status)
  const run = useMutation({
    mutationFn: () => deploy(app.slug),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['apps'] }),
  })
  // The log stays mounted while it closes; squares seen on first render don't animate in.
  const [logId, setLogId] = useState(active ? last.id : undefined)
  useEffect(() => {
    if (active) setLogId(last.id)
  }, [active, last?.id])
  const seen = useRef(new Set(app.deployments.map((d) => d.id)))

  const db = app.database
  const where = db
    ? `${db.name} ${db.version}`
    : [app.domain, app.branch].filter(Boolean).join(' · ')
  const state = !last
    ? t.apps.neverDeployed
    : active
      ? t.apps.deploying
      : last.status === 'failed'
        ? t.apps.failedAgo(ago(last.finished_at ?? last.created_at))
        : t.apps.liveAgo(ago(last.finished_at ?? last.created_at))

  return (
    <section
      className={`rounded-2xl ring-1 ring-line ${active ? 'bg-white shadow-sm' : 'bg-white/60'}`}
    >
      <div className="p-5 flex items-center gap-3">
        <Dot status={last?.status} />
        {app.source.kind === 'template' && <DbLogo id={app.source.name} />}
        <Link
          to={db ? '/apps/$slug/connection' : '/apps/$slug'}
          params={{ slug: app.slug }}
          className="min-w-0 group"
        >
          <div className="font-medium text-base group-hover:underline underline-offset-4">
            {app.slug}
          </div>
          <div
            className={`text-xs truncate ${last?.status === 'failed' ? 'text-bad' : 'text-muted'}`}
          >
            {where} · {state}
          </div>
        </Link>
        <Button
          ghost={!active}
          className="ms-auto"
          disabled={active || run.isPending}
          onClick={() => run.mutate()}
        >
          {t.app.deploy}
        </Button>
      </div>
      <div
        onTransitionEnd={(e) => e.target === e.currentTarget && !active && setLogId(undefined)}
        className={`grid transition-[grid-template-rows] duration-300 ease-(--ease-out) ${active ? 'grid-rows-[1fr]' : 'grid-rows-[0fr]'}`}
      >
        <div className="min-h-0 overflow-hidden">
          {logId !== undefined && (
            <LiveLog url={`/api/deployments/${logId}/log`} className="mx-5 mb-4 max-h-64" />
          )}
        </div>
      </div>
      {app.deployments.length > 0 && (
        <div className="px-5 pb-4 flex gap-1.5 items-center text-xs text-muted">
          {app.deployments.slice(0, 10).map((d) => (
            <Square key={d.id} d={d} fresh={!seen.current.has(d.id)} />
          ))}
        </div>
      )}
    </section>
  )
}

/** One quiet line when the server is fine; a banner above the apps when not. */
function Server() {
  const {
    data: checks,
    refetch,
    isFetching,
  } = useQuery({
    queryKey: ['server'],
    queryFn: (): Promise<Check[]> => api('/api/server').then((r) => r.json()),
  })
  const [all, setAll] = useState(false)
  if (!checks) return null
  const problems = checks
    .filter((c) => c.level !== 'ok')
    .sort((a, b) => Number(a.level !== 'bad') - Number(b.level !== 'bad'))
  if (problems.length === 0) return null
  const n = problems.length
  return (
    <section className="mb-6 rounded-2xl bg-white ring-1 ring-[#efc9bd] overflow-hidden">
      <div className="px-5 py-3 flex items-center gap-3 bg-[#fbeee9]">
        <span className="size-2.5 rounded-full bg-bad" />
        <span className="font-medium">{t.apps.warnings(n)}</span>
        <Button
          ghost
          className="ms-auto !py-1.5 text-xs"
          disabled={isFetching}
          onClick={() => refetch()}
        >
          {t.apps.recheck}
        </Button>
      </div>
      <ul className="divide-y divide-line">
        {(all ? problems : problems.slice(0, 3)).map((c) => (
          <li key={c.code + c.args.join()} className="p-5 flex gap-3">
            <span className={c.level === 'bad' ? 'text-bad' : 'text-run'}>!</span>
            <div className="flex-1 min-w-0">
              <div>{checkTitle(c)}</div>
              {checkDetail(c) && <div className="text-xs text-muted mt-0.5">{checkDetail(c)}</div>}
              {c.fix && (
                <div className="mt-2 flex gap-2 items-center">
                  <code className="flex-1 font-mono text-xs bg-term text-term-text rounded-lg px-3 py-2 truncate">
                    {c.fix}
                  </code>
                  <Copy text={c.fix} />
                </div>
              )}
            </div>
          </li>
        ))}
        {!all && n > 3 && (
          <li>
            <button
              className="w-full px-5 py-3 text-start text-sm text-muted hover:text-ink"
              onClick={() => setAll(true)}
            >
              {t.apps.more(n - 3)}
            </button>
          </li>
        )}
      </ul>
    </section>
  )
}

export function ServerLine() {
  const { data: checks } = useQuery({
    queryKey: ['server'],
    queryFn: (): Promise<Check[]> => api('/api/server').then((r) => r.json()),
  })
  const ok = checks?.every((c) => c.level === 'ok')
  return (
    <div className="mt-6 text-xs text-muted flex items-center gap-2">
      {ok && (
        <>
          <span className="size-2 rounded-full bg-ok" />
          {t.apps.serverOk} · {checks!.map(checkTitle).join(' · ')}
        </>
      )}
      <Version className="ms-auto" />
    </div>
  )
}

const checkTitle = ({ code, args: [a = '', b = ''] }: Check) => {
  const text = t.check[code as keyof typeof t.check]
  return typeof text === 'function' ? text(a, b) : (text ?? code)
}

const checkDetail = (c: Check) =>
  c.code === 'disk_full' ? c.args[1] : c.code === 'port_open' ? t.check.port_open_detail : null
