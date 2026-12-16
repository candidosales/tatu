import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useLocation, useNavigate, useParams, type NavigateOptions } from '@tanstack/react-router'
import { Fragment, useEffect, useRef, useState } from 'react'
import { tinykeys } from 'tinykeys'
import { api, deploy, fetchApps, json, type App } from '../api'
import { isSlug } from '../slug'
import type { CronJobs } from '../bindings/CronJobs'
import { LANGS, lang, setLang, t, type Lang } from '../i18n'
import { Dot } from './kit'

export const mac = /Mac|iPhone|iPad/.test(navigator.userAgent)
const shortcut = (key: string) => (mac ? `⇧⌘${key}` : `Ctrl+Shift+${key}`)

/** The ⌘ button in the top bar opens the palette through this event. */
export const openPalette = () => window.dispatchEvent(new Event('palette'))

type Verb = 'deploy' | 'logs' | 'terminal' | 'variables'
type Page =
  | { k: 'root' }
  | { k: 'app'; slug: string }
  | { k: 'pick'; verb: Verb }
  | { k: 'cron'; slug: string }
  | { k: 'domain'; slug: string }
  | { k: 'lang' }

type Item = {
  id: string
  label: string
  group?: string
  sub?: string
  app?: App
  keys?: string
  danger?: boolean
  /** Enter runs it; without `run`, Enter opens `page`. */
  run?: () => void
  /** → (and ›) opens this list. */
  page?: Page
}

const kbd = 'inline-block min-w-5 px-1.5 rounded-md text-[11px] text-center font-sans'

/** ⌘K anywhere but the sign-in screen. Built on the native <dialog>: Esc, the
 * backdrop and the focus trap come from the browser. Opened on an app page, it
 * starts inside that app; ⌫ on an empty field goes back a level. */
export function Palette() {
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const path = useLocation({ select: (l) => l.pathname })
  const { slug } = useParams({ strict: false }) as { slug?: string }
  const here = isSlug(slug) ? slug : undefined
  const dialog = useRef<HTMLDialogElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const list = useRef<HTMLUListElement>(null)
  const [open, setOpen] = useState(false)
  const [stack, setStack] = useState<Page[]>([{ k: 'root' }])
  const [query, setQuery] = useState('')
  const [active, setActive] = useState(0)
  const [error, setError] = useState('')
  const page = stack.at(-1)!
  const p = t.palette

  const apps = useQuery({ queryKey: ['apps'], queryFn: fetchApps, enabled: open }).data ?? []
  const cronSlug = page.k === 'cron' ? page.slug : ''
  const cron = useQuery({
    queryKey: ['cron', cronSlug],
    queryFn: (): Promise<CronJobs> => api(`/api/apps/${cronSlug}/cron`).then((r) => r.json()),
    enabled: !!cronSlug,
  }).data

  const reset = (next: Page[], q = '') => {
    setStack(next)
    setQuery(q)
    setActive(0)
    setError('')
  }
  const show = (next: Page[]) => {
    reset(next)
    setOpen(true)
    if (!dialog.current!.open) dialog.current!.showModal()
    input.current!.focus()
  }
  const close = () => dialog.current!.close()
  const push = (next: Page) =>
    reset(
      [...stack, next],
      next.k === 'domain' ? (apps.find((a) => a.slug === next.slug)?.domain ?? '') : '',
    )
  const go = (to: NavigateOptions) => {
    close()
    void navigate(to)
  }
  /** Runs a request; on failure the palette shows the message instead of closing. */
  const act = (request: () => Promise<unknown>) => {
    setError('')
    request().then(close, (e: Error) => {
      setError(e.message)
      setOpen(true)
      if (!dialog.current!.open) dialog.current!.showModal()
    })
  }
  const deployApp = (slug: string) =>
    act(async () => {
      await deploy(slug)
      await queryClient.invalidateQueries({ queryKey: ['apps'] })
      void navigate({ to: '/apps/$slug', params: { slug } })
    })

  const verbs: Record<Verb, [string, (slug: string) => void, string?]> = {
    deploy: [t.app.deploy, deployApp, shortcut('D')],
    logs: [p.logs, (slug) => go({ to: '/apps/$slug/logs', params: { slug } }), shortcut('L')],
    terminal: [p.terminal, (slug) => go({ to: '/apps/$slug/terminal', params: { slug } })],
    variables: [p.env, (slug) => go({ to: '/apps/$slug/variables', params: { slug } })],
  }

  useEffect(() => {
    if (path === '/login') return
    const start = (): Page[] => (here ? [{ k: 'root' }, { k: 'app', slug: here }] : [{ k: 'root' }])
    const toggle = (e: KeyboardEvent) => {
      e.preventDefault()
      if (dialog.current!.open) close()
      else show(start())
    }
    const verb = (v: 'deploy' | 'logs') => (e: KeyboardEvent) => {
      e.preventDefault()
      if (here) verbs[v][1](here)
      else show([{ k: 'root' }, { k: 'pick', verb: v }])
    }
    // Key* bindings catch non-Latin layouts, where e.key is not a Latin letter.
    const unbind = tinykeys(
      window,
      {
        '$mod+k': toggle,
        '$mod+KeyK': toggle,
        '$mod+Shift+d': verb('deploy'),
        '$mod+Shift+KeyD': verb('deploy'),
        '$mod+Shift+l': verb('logs'),
        '$mod+Shift+KeyL': verb('logs'),
      },
      // The palette's own input must still see ⌘K to close it.
      { ignore: () => false },
    )
    const onOpen = () => show(start())
    window.addEventListener('palette', onOpen)
    return () => {
      unbind()
      window.removeEventListener('palette', onOpen)
    }
  })

  const appItem = (a: App, run?: () => void, next?: Page): Item => ({
    id: a.slug,
    label: a.slug,
    group: p.apps,
    sub: a.domain ?? a.branch,
    app: a,
    run,
    page: next,
  })

  const items = (): Item[] => {
    switch (page.k) {
      case 'root':
        return [
          ...apps.map((a) =>
            appItem(a, () => go({ to: '/apps/$slug', params: { slug: a.slug } }), {
              k: 'app',
              slug: a.slug,
            }),
          ),
          ...(Object.keys(verbs) as Verb[]).map((verb) => ({
            id: verb,
            label: `${verbs[verb][0]}…`,
            group: p.actions,
            keys: verbs[verb][2],
            page: { k: 'pick', verb } as const,
          })),
          { id: 'new', label: p.newApp, group: p.actions, run: () => go({ to: '/new' }) },
          { id: 'server', label: p.server, group: p.actions, run: () => go({ to: '/server' }) },
          {
            id: 'alerts',
            label: t.alerts.title,
            group: p.actions,
            run: () => go({ to: '/server/alerts' }),
          },
          {
            id: 'account',
            label: t.account.title,
            group: p.actions,
            run: () => go({ to: '/account' }),
          },
          { id: 'lang', label: `${t.account.language}…`, group: p.actions, page: { k: 'lang' } },
          {
            id: 'signout',
            label: p.signOut,
            group: p.actions,
            run: () =>
              act(async () => {
                await api('/api/session', { method: 'DELETE' })
                void navigate({ to: '/login' })
              }),
          },
        ]
      case 'app': {
        const a = apps.find((x) => x.slug === page.slug)
        if (!a) return []
        const slug = a.slug
        return [
          { id: 'deploy', label: p.deployNow, keys: shortcut('D'), run: () => deployApp(slug) },
          ...(['logs', 'terminal', 'variables'] as const).map((verb) => ({
            id: verb,
            label: verbs[verb][0],
            keys: verbs[verb][2],
            run: () => verbs[verb][1](slug),
          })),
          ...(a.database
            ? [
                {
                  id: 'connection',
                  label: p.connection,
                  run: () => go({ to: '/apps/$slug/connection', params: { slug } }),
                },
              ]
            : [
                { id: 'domain', label: `${p.domain}…`, page: { k: 'domain', slug } as const },
                { id: 'cron', label: `${p.runCron}…`, page: { k: 'cron', slug } as const },
              ]),
          ...(a.domain
            ? [
                {
                  id: 'url',
                  label: p.copyUrl,
                  run: () => {
                    void navigator.clipboard.writeText(
                      `${a.https ? 'https' : 'http'}://${a.domain}`,
                    )
                    close()
                  },
                },
              ]
            : []),
          {
            id: 'delete',
            label: `${t.app.deleteApp}…`,
            danger: true,
            run: () => go({ to: '/apps/$slug/delete', params: { slug } }),
          },
        ]
      }
      case 'pick': {
        const run = verbs[page.verb][1]
        return apps.map((a) => ({ ...appItem(a, () => run(a.slug)), group: undefined }))
      }
      case 'cron': {
        const slug = page.slug
        return (cron?.jobs ?? []).map((j) => ({
          id: String(j.id),
          label: j.title,
          sub: j.schedule,
          run: () =>
            act(async () => {
              await api(`/api/cron/${j.id}/run`, { method: 'POST' })
              await queryClient.invalidateQueries({ queryKey: ['cron', slug] })
              void navigate({ to: '/apps/$slug/cron', params: { slug } })
            }),
        }))
      }
      case 'domain': {
        const a = apps.find((x) => x.slug === page.slug)
        const domain = query.trim().toLowerCase()
        if (!a || !domain) return []
        return [
          {
            id: 'use',
            label: p.use(domain),
            run: () =>
              act(async () => {
                await api(`/api/apps/${a.slug}/domain`, {
                  method: 'PUT',
                  ...json({ domain, port: a.port, https: a.https }),
                })
                await queryClient.invalidateQueries({ queryKey: ['apps'] })
                void navigate({ to: '/apps/$slug/domain', params: { slug: a.slug } })
              }),
          },
        ]
      }
      case 'lang':
        return (Object.entries(LANGS) as [Lang, string][]).map(([code, name]) => ({
          id: code,
          label: name,
          sub: code === lang ? '✓' : undefined,
          run: () => (code === lang ? close() : setLang(code)),
        }))
    }
  }

  const q = page.k === 'domain' ? '' : query.trim().toLowerCase()
  const shown = items().filter((i) => `${i.label} ${i.sub ?? ''}`.toLowerCase().includes(q))
  const sel = shown[Math.min(active, shown.length - 1)]
  const choose = (i: Item) => (i.run ? i.run() : i.page && push(i.page))
  const rtl = document.dir === 'rtl'

  useEffect(() => {
    list.current?.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' })
  }, [active, page])

  const crumb = (pg: Page) => {
    switch (pg.k) {
      case 'app':
        return (
          <>
            <Dot status={apps.find((a) => a.slug === pg.slug)?.deployments[0]?.status} />
            {pg.slug}
          </>
        )
      case 'pick':
        return verbs[pg.verb][0]
      case 'cron':
        return p.runCron
      case 'domain':
        return p.domain
      case 'lang':
        return t.account.language
      default:
        return null
    }
  }

  return (
    <dialog
      ref={dialog}
      aria-label={p.open}
      onClose={() => setOpen(false)}
      onClick={(e) => e.target === e.currentTarget && close()}
      className="mx-auto mt-24 w-[min(560px,calc(100vw-2rem))] max-h-[min(600px,calc(100dvh-8rem))] rounded-[1.25rem] bg-white text-ink ring-1 ring-line shadow-[0_24px_64px_-16px_rgb(43_38_32/0.35)] backdrop:bg-ink/20 open:flex open:animate-rise"
    >
      <div className="flex flex-col min-h-0 w-full p-2">
        <div className="flex items-center gap-2 px-2 min-h-11 rounded-xl bg-sand">
          {stack.length === 1 ? (
            <svg
              width="16"
              height="16"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              strokeWidth="2"
              className="ms-1 shrink-0 text-muted"
              aria-hidden
            >
              <circle cx="11" cy="11" r="7" />
              <path d="m20 20-3.5-3.5" />
            </svg>
          ) : (
            stack.slice(1).map((pg, i) => (
              <Fragment key={i}>
                {i > 0 && (
                  <span className="text-muted rtl:-scale-x-100" aria-hidden>
                    ›
                  </span>
                )}
                <span className="flex items-center gap-2 px-2.5 py-0.5 rounded-lg bg-white ring-1 ring-line font-medium whitespace-nowrap">
                  {crumb(pg)}
                </span>
              </Fragment>
            ))
          )}
          <input
            ref={input}
            role="combobox"
            aria-expanded
            aria-controls="palette-list"
            aria-activedescendant={sel && `palette-${sel.id}`}
            aria-label={p.search}
            placeholder={stack.length === 1 ? p.search : undefined}
            spellCheck={false}
            autoComplete="off"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value)
              setActive(0)
            }}
            onKeyDown={(e) => {
              if (e.nativeEvent.isComposing) return
              const fwd = rtl ? 'ArrowLeft' : 'ArrowRight'
              const back = rtl ? 'ArrowRight' : 'ArrowLeft'
              if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
                e.preventDefault()
                const n = shown.length || 1
                setActive((Math.min(active, n - 1) + (e.key === 'ArrowDown' ? 1 : n - 1)) % n)
              } else if (e.key === 'Enter') {
                e.preventDefault()
                if (sel) choose(sel)
              } else if (
                e.key === fwd &&
                sel?.page &&
                e.currentTarget.selectionStart === query.length
              ) {
                e.preventDefault()
                push(sel.page)
              } else if ((e.key === 'Backspace' || e.key === back) && !query && stack.length > 1) {
                e.preventDefault()
                reset(stack.slice(0, -1))
              }
            }}
            className={`flex-1 min-w-0 py-2.5 bg-transparent outline-none placeholder:text-muted ${page.k === 'domain' ? 'font-mono text-[13px]' : ''}`}
          />
        </div>
        {error && <p className="px-3 pt-3 text-bad whitespace-pre-line">{error}</p>}
        <ul
          ref={list}
          id="palette-list"
          role="listbox"
          className="mt-2 overflow-y-auto min-h-0 text-[15px]"
        >
          {shown.map((i, n) => {
            const on = i === sel
            return (
              <Fragment key={i.id}>
                {i.group && i.group !== shown[n - 1]?.group && (
                  <li role="presentation" className="px-3 pt-3 pb-1 text-xs text-muted">
                    {i.group}
                  </li>
                )}
                <li
                  id={`palette-${i.id}`}
                  role="option"
                  aria-selected={on}
                  onMouseMove={() => n !== active && setActive(n)}
                  onClick={() => choose(i)}
                  className={`flex items-center gap-3 px-3 py-2 rounded-xl cursor-pointer ${on ? 'bg-ink text-sand' : i.danger ? 'text-bad' : ''}`}
                >
                  {i.app && <Dot status={i.app.deployments[0]?.status} />}
                  <span className="me-auto truncate">
                    <Mark text={i.label} q={q} />
                  </span>
                  {i.sub && (
                    <span className={`text-xs truncate ${on ? 'text-[#b3a794]' : 'text-muted'}`}>
                      {i.sub}
                    </span>
                  )}
                  {i.keys && (
                    <kbd
                      className={`${kbd} ring-1 ${on ? 'ring-[#5a5045] text-term-text' : 'ring-line text-muted bg-[#faf7f1]'}`}
                    >
                      {i.keys}
                    </kbd>
                  )}
                  {i.page && (
                    <span aria-hidden className={`rtl:-scale-x-100 ${on ? '' : 'text-muted'}`}>
                      ›
                    </span>
                  )}
                </li>
              </Fragment>
            )
          })}
        </ul>
        {!shown.length && q && <p className="px-3 py-6 text-center text-muted">{p.none}</p>}
        {sel && (
          <div className="flex justify-end gap-4 border-t border-line mt-2 px-3 pt-2 pb-0.5 text-xs text-muted">
            {stack.length > 1 && (
              <span>
                {p.back} <kbd className={`${kbd} ring-1 ring-line`}>⌫</kbd>
              </span>
            )}
            {sel.run && sel.page && (
              <span>
                {p.more} <kbd className={`${kbd} ring-1 ring-line`}>{rtl ? '←' : '→'}</kbd>
              </span>
            )}
            <span>
              {sel.run && sel.page ? p.go : p.run}{' '}
              <kbd className={`${kbd} ring-1 ring-line`}>↵</kbd>
            </span>
          </div>
        )}
      </div>
    </dialog>
  )
}

function Mark({ text, q }: { text: string; q: string }) {
  const at = q ? text.toLowerCase().indexOf(q) : -1
  if (at < 0) return text
  return (
    <>
      {text.slice(0, at)}
      <b className="font-semibold">{text.slice(at, at + q.length)}</b>
      {text.slice(at + q.length)}
    </>
  )
}
