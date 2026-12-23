import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useEffect, useRef, useState, type ReactNode } from 'react'
import { api, connectGitHub, fetchGitHub, fetchGitLab, fetchVersion, json } from '../api'
import type { Port } from '../bindings/Port'
import type { Security } from '../bindings/Security'
import { t } from '../i18n'
import { GitLabConnect } from '../ui/gitlab'
import { AlertsRow } from './Alerts'
import { BackupsRow } from './Backups'
import { ask, Button, Input, Skeleton } from '../ui/kit'
import { Version } from '../ui/Version'

type Level = 'ok' | 'warn' | 'bad'
type Action = { action: string } & Record<string, unknown>
type Item = {
  key: string
  title: string
  level: Level
  state: string
  action?: string
  body: ReactNode
}

const exposed = (p: Port) =>
  p.reach !== 'local' &&
  p.reach !== 'blocked' &&
  p.reach !== 'limited' &&
  p.reach !== 'unknown' &&
  (!p.expected || p.reach === 'docker')

function useAct() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (body: Action) => api('/api/server/security', { method: 'POST', ...json(body) }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['security'] }),
  })
}

export function Server() {
  const { data: s, error } = useQuery({
    queryKey: ['security'],
    queryFn: (): Promise<Security> => api('/api/server/security').then((r) => r.json()),
    refetchInterval: (q) =>
      q.state.data?.ssh.revert_in != null || q.state.data?.access.pending ? 2000 : false,
  })
  const [open, setOpen] = useState<string>()
  const [start, setStart] = useState(false)
  const [rebooting, setRebooting] = useState(false)

  const items =
    s &&
    (
      [
        firewall(s),
        ports(s),
        updates(s, start, () => setRebooting(true)),
        fail2ban(s),
        ssh(s),
        activity(s),
      ] as Item[]
    ).sort((a, b) => rank(a.level) - rank(b.level))
  const toggle = (key: string) => {
    setStart(false)
    setOpen(open === key ? undefined : key)
  }

  return (
    <div className="max-w-3xl mx-auto py-10 px-6">
      <Link to="/" className="text-xs text-muted hover:text-ink">
        {t.nav.back}
      </Link>
      <div className="mt-3 flex items-baseline gap-4">
        <h1 className="font-display tracking-tight text-3xl font-bold">{t.server.title}</h1>
        <span className="text-xs text-muted">{s?.os}</span>
      </div>
      {rebooting && <Rebooting />}
      {s?.access.pending && <Trial key={s.access.pending} s={s} />}
      {!rebooting && error && <p className="mt-6 text-bad">{error.message}</p>}
      {s?.ssh.revert_in != null && <Pending seconds={s.ssh.revert_in} />}
      <div className={rebooting ? 'hidden' : ''}>
        <h2 className={heading}>{t.server.security}</h2>
        {items ? (
          <div className={group}>
            {items.map((it) => (
              <section key={it.key}>
                <div className="px-5 py-3.5 flex items-center gap-3">
                  <button
                    onClick={() => toggle(it.key)}
                    className="flex-1 min-w-0 flex items-center gap-3 text-start cursor-pointer"
                  >
                    <Status level={it.level} />
                    {it.key === 'firewall' ? (
                      <span className="flex flex-col gap-1 sm:flex-row sm:items-center sm:gap-3">
                        <span className="font-medium">{it.title}</span>
                        <span className="text-xs text-muted">{it.state}</span>
                      </span>
                    ) : (
                      <>
                        <span className="font-medium">{it.title}</span>
                        <span className="text-xs text-muted truncate">{it.state}</span>
                      </>
                    )}
                  </button>
                  {it.action && open !== it.key && (
                    <Button
                      className={`${small} ${inRow}`}
                      onClick={() => {
                        setStart(true)
                        setOpen(it.key)
                      }}
                    >
                      {it.action}
                    </Button>
                  )}
                  <button
                    tabIndex={-1}
                    aria-hidden
                    onClick={() => toggle(it.key)}
                    className="text-muted cursor-pointer"
                  >
                    {open === it.key ? '▾' : '▸'}
                  </button>
                </div>
                {open === it.key && <div className="px-5 py-4 border-t border-line">{it.body}</div>}
              </section>
            ))}
          </div>
        ) : (
          !error && <Skeleton rows={6} />
        )}
        <div className={`mt-8 ${group}`}>
          <AlertsRow />
          <BackupsRow />
        </div>
        <h2 className={heading}>{t.server.integrations}</h2>
        <div className={group}>
          <GitHubRow />
          <GitLabRow />
        </div>
        <TatuRow />
      </div>
      <Version className="mt-10 block ms-auto" />
    </div>
  )
}

export const heading = 'mt-8 mb-2 text-xs font-medium text-muted uppercase tracking-wider'
export const small = 'py-1.5 px-4 text-xs'
/** A button inside a row eats into the row's padding, so the row is as tall with it as without. */
const inRow = '-my-2'
export const group = 'rounded-2xl bg-white ring-1 ring-line divide-y divide-line'

export const GitHubLogo = () => (
  <svg className="size-6 shrink-0" viewBox="0 0 16 16" fill="currentColor" aria-hidden>
    <path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38v-1.33c-2.23.48-2.7-1.07-2.7-1.07-.36-.92-.89-1.17-.89-1.17-.73-.5.06-.49.06-.49.8.06 1.23.83 1.23.83.72 1.22 1.87.87 2.33.66.07-.52.28-.87.5-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82a7.6 7.6 0 0 1 4 0c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48v2.2c0 .21.15.46.55.38A8 8 0 0 0 16 8c0-4.42-3.58-8-8-8" />
  </svg>
)

export const GitLabLogo = () => (
  <svg
    className="size-6 shrink-0 text-[#e2432a]"
    viewBox="0 0 24 24"
    fill="currentColor"
    aria-hidden
  >
    <path d="m23.6 9.6-.03-.09L20.3.98a.85.85 0 0 0-1.62.08l-2.2 6.75H7.52L5.32 1.06A.85.85 0 0 0 3.7.98L.44 9.5l-.03.09a6.06 6.06 0 0 0 2 7l.01.01.03.02 4.97 3.72 2.46 1.86 1.5 1.13a1 1 0 0 0 1.22 0l1.5-1.13 2.46-1.86 5-3.74a6.06 6.06 0 0 0 2.04-7" />
  </svg>
)

function TatuRow() {
  const { data: v } = useQuery({ queryKey: ['version'], queryFn: fetchVersion })
  if (!v)
    return (
      <>
        <h2 className={heading}>Tatu</h2>
        <div className={group}>
          <section className="px-5 py-3.5 flex items-center gap-3">
            <span className="size-6" />
            <span className="font-medium">Tatu</span>
          </section>
        </div>
      </>
    )
  const tag = 'https://github.com/candidosales/tatu/releases/tag/v' + (v.latest ?? v.current)
  return (
    <>
      <h2 className={heading}>Tatu</h2>
      <div className={group}>
        <section className="px-5 py-3.5 flex flex-wrap items-center gap-3">
          <Status level={v.latest ? 'warn' : 'ok'} />
          <span className="font-medium">Tatu</span>
          <span className="text-xs text-muted font-mono">{v.current}</span>
          <span className="text-xs text-muted">
            {v.latest ? t.server.tatu.available(v.latest) : t.server.tatu.upToDate}
          </span>
          <span className="ms-auto flex gap-4 text-xs">
            <a href={tag} target="_blank" rel="noreferrer" className="underline">
              {t.server.tatu.notes}
            </a>
            {v.latest && (
              <a
                href="https://candidosales.github.io/tatu/maintenance/"
                target="_blank"
                rel="noreferrer"
                className="underline"
              >
                {t.server.tatu.upgrade}
              </a>
            )}
          </span>
        </section>
      </div>
    </>
  )
}

function GitHubRow() {
  const { data: gh } = useQuery({ queryKey: ['github'], queryFn: fetchGitHub })
  if (!gh)
    return (
      <section className="px-5 py-3.5 flex items-center gap-3">
        <GitHubLogo />
        <span className="font-medium">GitHub</span>
      </section>
    )
  const state = !gh.connected
    ? t.server.github.notConnected
    : gh.account
      ? `${gh.account} · ${t.server.github.repos(gh.repos ?? 0)}`
      : t.server.github.connected
  return (
    <section className="px-5 py-3.5 flex items-center gap-3">
      <GitHubLogo />
      <span className="font-medium">GitHub</span>
      <span className="flex-1 min-w-0 truncate text-xs text-muted" title={state}>
        {state}
      </span>
      <span className="ms-auto">
        {gh.manage_url ? (
          <a href={gh.manage_url} target="_blank" rel="noreferrer" className="text-xs underline">
            {t.server.github.manage}
          </a>
        ) : (
          <Button ghost className={`${small} ${inRow}`} onClick={() => void connectGitHub()}>
            {t.server.github.connect}
          </Button>
        )}
      </span>
    </section>
  )
}

function GitLabRow() {
  const queryClient = useQueryClient()
  const { data: gl } = useQuery({ queryKey: ['gitlab'], queryFn: fetchGitLab })
  const [open, setOpen] = useState(false)
  const off = useMutation({
    mutationFn: () => api('/api/gitlab', { method: 'DELETE' }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['gitlab'] }),
  })
  if (!gl)
    return (
      <section className="px-5 py-3.5 flex items-center gap-3">
        <GitLabLogo />
        <span className="font-medium">GitLab</span>
      </section>
    )
  const state = gl.connected
    ? `@${gl.username} · ${gl.base_url?.replace(/^https?:\/\//, '')}`
    : t.server.github.notConnected
  return (
    <section>
      <div className="px-5 py-3.5 flex items-center gap-3">
        <GitLabLogo />
        <span className="font-medium">GitLab</span>
        <span className="flex-1 min-w-0 truncate text-xs text-muted" title={state}>
          {state}
        </span>
        <span className="ms-auto">
          {gl.connected ? (
            <Button
              ghost
              className={`${small} ${inRow}`}
              disabled={off.isPending}
              onClick={async () =>
                (await ask({ ...t.gitlab.confirmDisconnect, action: t.gitlab.disconnect })) &&
                off.mutate()
              }
            >
              {t.gitlab.disconnect}
            </Button>
          ) : (
            <Button ghost className={`${small} ${inRow}`} onClick={() => setOpen(!open)}>
              {t.server.github.connect}
            </Button>
          )}
        </span>
      </div>
      {open && !gl.connected && (
        <div className="px-5 pb-5">
          <GitLabConnect />
        </div>
      )}
    </section>
  )
}

const rank = (l: Level) => ({ bad: 0, warn: 1, ok: 2 })[l]

export function Status({ level }: { level: Level }) {
  if (level === 'ok')
    return (
      <span className="size-6 shrink-0 rounded-full bg-ok text-white grid place-items-center text-xs">
        ✓
      </span>
    )
  return (
    <span
      className={`size-6 shrink-0 rounded-full grid place-items-center text-xs font-medium ${level === 'bad' ? 'bg-bad text-white' : 'ring-2 ring-run text-run'}`}
    >
      !
    </span>
  )
}

function Pending({ seconds }: { seconds: number }) {
  const act = useAct()
  return (
    <div className="mt-6 rounded-2xl bg-white ring-2 ring-run px-5 py-4 flex items-center gap-4">
      <div className="flex-1">
        <div className="font-medium">{t.server.pending.title}</div>
        <div className="text-xs text-muted">{t.server.pending.revert(seconds)}</div>
      </div>
      <Button disabled={act.isPending} onClick={() => act.mutate({ action: 'ssh-confirm' })}>
        {t.server.pending.confirm}
      </Button>
    </div>
  )
}

// ---------- items: each returns its status line and the body it opens to

const labels = t.server.access
const rules: Record<string, string> = {
  deny: labels.deny,
  allow: labels.allow,
  any: labels.any,
  limited: labels.limited,
  none: labels.none,
}
const ruleLabel = (key: string) => rules[key] ?? labels.unknown

function firewall(s: Security): Item {
  const a = s.access
  const limited =
    !a.drift &&
    (a.sources.length > 0 ||
      (a.ssh_rules.includes('limited') &&
        a.ssh_rules.every((rule) => rule === 'limited' || rule === 'none') &&
        a.policy.every((p) => p === 'deny')))
  const wide = !limited && a.ssh_rules.includes('any')
  // Open SSH is fine while logins can't be guessed; limiting by IP is optional and can lock you out.
  const checks = [a.policy.every((p) => p === 'deny'), !s.ssh.password, !!s.fail2ban?.active]
  const passed = checks.filter(Boolean).length
  return {
    key: 'firewall',
    title: labels.title,
    level:
      a.drift || (wide && s.ssh.password)
        ? 'bad'
        : passed < checks.length || a.pending
          ? 'warn'
          : 'ok',
    state: a.drift ? labels.drift : labels.protections(passed, checks.length),
    body: (
      <Firewall
        key={a.pending ?? a.sources.join()}
        s={s}
        checks={checks}
        limited={limited}
        wide={wide}
      />
    ),
  }
}

function Firewall({
  s,
  checks,
  limited,
  wide,
}: {
  s: Security
  checks: boolean[]
  limited: boolean
  wide: boolean
}) {
  const a = s.access
  const act = useAct()
  const [value, setValue] = useState(a.sources.join(', '))
  const [review, setReview] = useState<'edit' | 'test' | 'remove'>('edit')
  const [limiting, setLimiting] = useState(a.sources.length > 0)
  const sources = value.split(/[,،\s]+/).filter(Boolean)
  const removing = review === 'remove'
  const rows: [boolean, string][] = [
    [checks[0], checks[0] ? labels.blocked : labels.allowed],
    [checks[1], checks[1] ? labels.keyOnly : labels.passwordOn],
    [checks[2], checks[2] ? labels.f2bOn : labels.f2bOff],
  ]
  return (
    <div className="space-y-4 text-sm">
      <ul className="divide-y divide-line">
        {rows.map(([ok, text], i) => (
          <li key={i} className="py-3 first:pt-0 flex items-center gap-3">
            <Status level={ok ? 'ok' : 'bad'} />
            <span className={ok ? '' : 'font-medium'}>{text}</span>
          </li>
        ))}
        <li className="py-3 flex items-center gap-3">
          {wide && s.ssh.password ? (
            <Status level="bad" />
          ) : (
            <span className="size-6 shrink-0 rounded-full ring-2 ring-line" />
          )}
          <span className={`flex-1 ${wide && s.ssh.password ? 'font-medium' : 'text-muted'}`}>
            {limited
              ? labels.trusted
              : !wide
                ? 'SSH · ' + labels.unknown
                : s.ssh.password
                  ? labels.sshPasswords
                  : labels.sshSafe}
          </span>
          {!limiting && (
            <Button ghost className={small} onClick={() => setLimiting(true)}>
              {labels.limit}
            </Button>
          )}
        </li>
      </ul>
      <details>
        <summary className="cursor-pointer text-xs text-muted">{labels.rules}</summary>
        <div className="overflow-x-auto">
          <Table
            cols={['', 'IPv4', 'IPv6']}
            rows={[
              [labels.policy, ...a.policy.map(ruleLabel)],
              ['UFW · SSH ' + s.ssh.port, ...a.ssh_rules.map(ruleLabel)],
              [
                'Tatu · SSH ' + s.ssh.port,
                ...[false, true].map((v6) =>
                  a.drift
                    ? labels.unknown
                    : !a.sources.length
                      ? labels.none
                      : a.sources.filter((ip) => ip.includes(':') === v6).join(', ') || labels.deny,
                ),
              ],
            ]}
          />
        </div>
      </details>
      {a.drift ? (
        <p className="text-bad">{labels.drift}</p>
      ) : !limiting ? null : !a.available ? (
        <p>{labels.unavailable}</p>
      ) : (
        !a.pending &&
        s.ssh.revert_in == null && (
          <>
            {review === 'edit' ? (
              <>
                <label className="block">
                  {labels.limited} · IP / CIDR
                  <Input
                    dir="ltr"
                    className="mt-2 font-mono text-sm"
                    placeholder="192.0.2.1, 2001:db8::/64"
                    value={value}
                    onChange={(e) => setValue(e.target.value)}
                  />
                </label>
                <p className="text-xs text-muted">{labels.separate} · 1–16</p>
                <div className="flex flex-wrap gap-3">
                  <Button
                    disabled={!sources.length || sources.length > 16}
                    onClick={() => setReview('test')}
                  >
                    {labels.review} →
                  </Button>
                  {!!a.sources.length && (
                    <Button ghost onClick={() => setReview('remove')}>
                      {labels.remove}
                    </Button>
                  )}
                </div>
              </>
            ) : (
              <>
                <b>
                  {labels.review} · SSH {s.ssh.port}
                </b>
                <p className="break-words font-mono" dir="ltr">
                  {removing ? labels.remove + ' · Tatu' : sources.join(', ')}
                </p>
                {!removing && <p>{labels.hint}</p>}
                <p className="text-xs text-muted">{t.server.pending.revert(60)}</p>
                <div className="flex gap-3">
                  <Button
                    ghost
                    disabled={act.isPending}
                    onClick={() => {
                      act.reset()
                      setReview('edit')
                    }}
                  >
                    {t.login.back}
                  </Button>
                  <Button
                    disabled={act.isPending}
                    onClick={() =>
                      act.mutate(
                        removing
                          ? { action: 'access-remove', port: s.ssh.port }
                          : { action: 'access-test', port: s.ssh.port, sources },
                      )
                    }
                  >
                    {t.kit.apply}
                  </Button>
                </div>
                {act.error?.message.includes('invalid_source') ? (
                  <p className="text-bad">{labels.invalid}</p>
                ) : (
                  <Err m={act} />
                )}
              </>
            )}
          </>
        )
      )}
    </div>
  )
}

function Trial({ s }: { s: Security }) {
  const act = useAct()
  const a = s.access
  return (
    <div className="mt-5 rounded-xl bg-run/10 p-4 space-y-2 text-sm" role="status">
      <b>{t.server.pending.title}</b>
      <p className="break-words">
        SSH {s.ssh.port} · {a.sources.join(', ') || labels.remove}
      </p>
      <p>{t.server.pending.revert(a.seconds)}</p>
      <div className="flex flex-wrap gap-3">
        <Button
          disabled={act.isPending || a.seconds <= 0 || a.drift}
          onClick={() => act.mutate({ action: 'access-confirm', token: a.pending })}
        >
          {t.server.pending.confirm}
        </Button>
        <Button
          ghost
          disabled={act.isPending}
          onClick={() => act.mutate({ action: 'access-revert', token: a.pending })}
        >
          {labels.undo}
        </Button>
      </div>
      <Err m={act} />
    </div>
  )
}

function ports(s: Security) {
  const bad = s.ports.filter(exposed)
  const ufw =
    s.ufw == null
      ? t.server.ports.ufwMissing
      : s.ufw === 'active'
        ? t.server.ports.ufwOn
        : t.server.ports.ufwOff
  return {
    key: 'portas',
    title: t.server.ports.title,
    level: (bad.length
      ? 'bad'
      : s.ufw === 'active' && !s.ports.some((p) => p.reach === 'unknown')
        ? 'ok'
        : 'warn') as Level,
    state: bad.length
      ? t.server.ports.exposedState(bad.map((p) => p.port).join(', '), bad.length)
      : t.server.ports.onlyState(
          s.ports
            .filter((p) => p.reach !== 'local' && p.reach !== 'blocked')
            .map((p) => p.port)
            .join(', '),
          ufw,
        ),
    body: (
      <>
        {bad.map((p) => (
          <div
            key={p.port}
            className="rounded-xl bg-bad/8 ring-1 ring-bad/30 px-4 py-3 text-xs mb-3"
          >
            <b>{t.server.ports.isOpen(p.port)}</b>{' '}
            {p.reach === 'docker' ? (
              <>
                {t.server.ports.dockerBypass}{' '}
                <code className="font-mono">"127.0.0.1:{p.port}:…"</code>
              </>
            ) : p.reach === 'allowed' ? (
              <code className="font-mono">ufw delete allow {p.port}</code>
            ) : (
              t.server.ports.noFirewall
            )}
          </div>
        ))}
        <Table
          cols={[...t.server.ports.cols, '', '']}
          rows={s.ports.map((p) => [
            <span className="font-mono">{p.port}</span>,
            p.process,
            <span className="text-muted">{t.server.reach[p.reach]}</span>,
            p.reach === 'unknown' ? (
              labels.unknown
            ) : exposed(p) ? (
              <span className="text-bad font-medium">{t.server.ports.exposed}</span>
            ) : (
              <span className="text-ok">{t.server.ports.ok}</span>
            ),
          ])}
        />
        <p className="mt-4 text-xs text-muted">{ufw}</p>
      </>
    ),
  }
}

function updates(s: Security, start: boolean, onReboot: () => void) {
  const sec = s.updates.filter((u) => u.security).length
  const other = s.updates.length - sec
  const parts = [
    sec > 0 && t.server.updates.security(sec),
    other > 0 && t.server.updates.other(other),
    !s.updates.length && t.server.updates.upToDate,
    s.reboot && t.server.updates.rebootNeeded,
    s.auto_updates !== true && t.server.updates.autoOff,
  ].filter(Boolean)
  return {
    key: 'atualizacoes',
    title: t.server.updates.title,
    level: (sec || s.reboot || s.auto_updates !== true ? 'warn' : 'ok') as Level,
    state: parts.join(' · '),
    action: s.updates.length > 0 ? t.server.updates.updateAll : undefined,
    body: <Updates s={s} start={start} onReboot={onReboot} />,
  }
}

function Updates({ s, start, onReboot }: { s: Security; start: boolean; onReboot: () => void }) {
  const queryClient = useQueryClient()
  const auto = useAct()
  const [log, setLog] = useState<string>()
  const [running, setRunning] = useState(false)
  const [failed, setFailed] = useState(false)
  const pre = useRef<HTMLPreElement>(null)
  useEffect(() => {
    pre.current?.scrollTo({ top: pre.current.scrollHeight })
  }, [log])

  async function follow(method: 'GET' | 'POST') {
    let all = ''
    try {
      const res = await api('/api/server/security/upgrade', { method })
      const reader = res.body!.pipeThrough(new TextDecoderStream()).getReader()
      for (;;) {
        const { value, done } = await reader.read()
        if (done) break
        all += value
        setLog(all)
        setRunning(true)
      }
      if (!all) return setLog(undefined)
      const lines = all.trimEnd().split('\n')
      const code = lines.pop()
      setLog(lines.join('\n'))
      setFailed(code !== '0')
    } catch (err) {
      setLog(all + (err instanceof Error ? err.message : String(err)))
      setFailed(true)
    }
    setRunning(false)
    void queryClient.invalidateQueries({ queryKey: ['security'] })
  }

  useEffect(() => {
    if (start) upgrade()
    else void follow('GET')
  }, [])

  function upgrade() {
    setRunning(true)
    setFailed(false)
    setLog('')
    void follow('POST')
  }

  return (
    <>
      {log != null && (
        <pre
          ref={pre}
          className={`font-mono text-xs leading-5 p-4 rounded-xl bg-term text-term-text overflow-auto whitespace-pre-wrap h-56 ${failed ? 'ring-2 ring-bad' : ''}`}
        >
          {log || '…'}
        </pre>
      )}
      {!running && s.updates.length > 0 && (
        <div className={log != null ? 'mt-4' : ''}>
          <div className="flex justify-end mb-3">
            <Button ghost onClick={upgrade}>
              {t.server.updates.updateAll}
            </Button>
          </div>
          <Table
            cols={[...t.server.updates.cols, '']}
            rows={s.updates.map((u) => [
              <span className="font-mono">{u.name}</span>,
              <span className="font-mono text-muted">{u.current}</span>,
              <span className="font-mono">{u.new}</span>,
              u.security ? <span className="text-bad">{t.server.updates.securityTag}</span> : '',
            ])}
          />
        </div>
      )}
      {log != null && !running && !s.updates.length && !failed && (
        <p className="mt-3 text-muted">{t.server.updates.allUpdated}</p>
      )}
      <label className="mt-4 flex items-center gap-3 text-xs cursor-pointer">
        <Toggle
          on={s.auto_updates === true}
          disabled={auto.isPending}
          onChange={(on) => auto.mutate({ action: 'auto', on })}
        />
        {t.server.updates.auto}
      </label>
      <Err m={auto} />
      {!running && <Reboot s={s} onReboot={onReboot} />}
    </>
  )
}

function Reboot({ s, onReboot }: { s: Security; onReboot: () => void }) {
  const [asking, setAsking] = useState(false)
  const [typed, setTyped] = useState('')
  const reboot = useMutation({
    mutationFn: () =>
      api('/api/server/security', { method: 'POST', ...json({ action: 'reboot' }) }),
    onSuccess: onReboot,
  })
  return (
    <div className="mt-4 pt-4 border-t border-line">
      <div className="flex items-center gap-3">
        {asking ? (
          <>
            <span className="text-xs text-muted">
              {t.server.reboot.typeHost[0]} <span className="font-mono text-ink">{s.host}</span>{' '}
              {t.server.reboot.typeHost[1]}
            </span>
            <Input
              value={typed}
              onChange={(e) => setTyped(e.target.value)}
              className="ms-auto !w-36 !py-2 font-mono"
              autoComplete="off"
              autoFocus
            />
            <Button
              className="!bg-bad hover:!bg-bad/90"
              disabled={typed !== s.host || reboot.isPending}
              onClick={() => reboot.mutate()}
            >
              {t.server.reboot.reboot}
            </Button>
          </>
        ) : (
          <>
            {s.reboot && <span className="text-run">{t.server.reboot.kernel}</span>}
            <Button ghost className="ms-auto" onClick={() => setAsking(true)}>
              {t.server.reboot.rebootServer}
            </Button>
          </>
        )}
      </div>
      <Err m={reboot} />
    </div>
  )
}

/** Waits for the server to go down and come back, then reloads the page. */
function Rebooting() {
  const [seconds, setSeconds] = useState(0)
  useEffect(() => {
    let down = false
    const start = Date.now()
    const timer = setInterval(() => {
      setSeconds(Math.round((Date.now() - start) / 1000))
      fetch('/_ping', { cache: 'no-store' })
        .then((r) => {
          if (r.ok && down) location.reload()
        })
        .catch(() => {
          down = true
        })
    }, 3000)
    return () => clearInterval(timer)
  }, [])
  return (
    <section className="mt-8 rounded-2xl bg-white ring-2 ring-run px-6 py-5 flex items-center gap-3">
      <span className="size-2.5 rounded-full bg-run animate-pulse motion-reduce:animate-none" />
      {t.server.reboot.rebooting}
      <span className="ms-auto font-mono text-xs text-muted">
        {Math.floor(seconds / 60)}:{String(seconds % 60).padStart(2, '0')}
      </span>
    </section>
  )
}

function fail2ban(s: Security) {
  const f = s.fail2ban
  return {
    key: 'fail2ban',
    title: 'Fail2ban',
    level: (f?.active ? 'ok' : 'warn') as Level,
    state: !f
      ? t.server.fail2ban.notInstalled
      : !f.active
        ? t.server.fail2ban.off
        : t.server.fail2ban.state(f.banned.length, f.max_retry, f.find_min),
    body: <Fail2banBody s={s} />,
  }
}

function Fail2banBody({ s }: { s: Security }) {
  const f = s.fail2ban
  const install = useAct()
  const enable = useAct()
  const save = useAct()
  const unban = useAct()
  const [retry, setRetry] = useState(f?.max_retry ?? 5)
  const [find, setFind] = useState(f?.find_min ?? 10)
  const [ban, setBan] = useState(f && f.ban_min > 0 ? f.ban_min : 60)
  const [forever, setForever] = useState(f?.ban_min === -1)
  const [ignore, setIgnore] = useState(f?.ignore.join(' ') ?? '')

  if (!f)
    return (
      <>
        <Button
          disabled={install.isPending}
          onClick={() => install.mutate({ action: 'f2b-install' })}
        >
          {install.isPending ? t.server.fail2ban.installing : t.server.fail2ban.install}
        </Button>
        <Err m={install} />
      </>
    )
  return (
    <>
      <div className="divide-y divide-line">
        <Row label={t.server.fail2ban.on}>
          <Toggle
            on={f.active}
            label={t.server.fail2ban.on}
            disabled={enable.isPending}
            onChange={(on) => enable.mutate({ action: 'f2b-enable', on })}
          />
        </Row>
        <Row label={t.server.fail2ban.tries}>
          <Num value={retry} label={t.server.fail2ban.tries} onChange={setRetry} />
          <span className="text-xs text-muted">{t.server.fail2ban.in}</span>
          <Num value={find} label={t.server.fail2ban.min} onChange={setFind} />
          <span className="text-xs text-muted">{t.server.fail2ban.min}</span>
        </Row>
        <Row label={t.server.fail2ban.banFor}>
          {!forever && (
            <>
              <Num value={ban} label={t.server.fail2ban.banFor} onChange={setBan} />
              <span className="text-xs text-muted">{t.server.fail2ban.min}</span>
            </>
          )}
          <Seg
            options={[
              [t.server.fail2ban.time, false],
              [t.server.fail2ban.forever, true],
            ]}
            value={forever}
            onChange={setForever}
          />
        </Row>
        <Row label={t.server.fail2ban.neverBan}>
          <input
            value={ignore}
            onChange={(e) => setIgnore(e.target.value)}
            aria-label={t.server.fail2ban.neverBan}
            placeholder="189.40.0.0/16"
            className="flex-1 rounded-lg px-3 py-2 font-mono text-xs bg-sand ring-1 ring-line outline-none focus:ring-ink"
          />
        </Row>
      </div>
      <div className="mt-3 flex items-center justify-end gap-3">
        <Err m={save} />
        <Button
          disabled={save.isPending}
          onClick={() =>
            save.mutate({
              action: 'f2b',
              max_retry: retry,
              find_min: find,
              ban_min: forever ? -1 : ban,
              ignore: ignore.split(/[\s,]+/).filter(Boolean),
            })
          }
        >
          {t.kit.apply}
        </Button>
      </div>
      {f.banned.length > 0 && (
        <>
          <h3 className="mt-8 mb-2 text-xs font-medium">{t.server.fail2ban.banned}</h3>
          <Table
            cols={[...t.server.fail2ban.cols, '']}
            rows={f.banned.map((b) => [
              <span className="font-mono">{b.ip}</span>,
              <span className="text-muted">{b.until}</span>,
              <Small onClick={() => unban.mutate({ action: 'unban', ip: b.ip })}>
                {t.server.fail2ban.unban}
              </Small>,
            ])}
          />
          <Err m={unban} />
        </>
      )}
    </>
  )
}

const ROOT: [string, string][] = [
  [t.server.ssh.keyOnly, 'prohibit-password'],
  [t.server.ssh.password, 'yes'],
  [t.server.ssh.blocked, 'no'],
]

function ssh(s: Security) {
  const x = s.ssh
  const root = ROOT.find(([, v]) => v === x.root)?.[0] ?? x.root
  return {
    key: 'ssh',
    title: 'SSH',
    level: (x.password || x.root === 'yes' || x.revert_in != null ? 'warn' : 'ok') as Level,
    state: t.server.ssh.state(
      x.password ? t.server.ssh.passwordOn : t.server.ssh.keyOnly,
      root,
      x.keys.length,
    ),
    body: <SshBody s={s} />,
  }
}

function SshBody({ s }: { s: Security }) {
  const x = s.ssh
  const save = useAct()
  const remove = useAct()
  const [password, setPassword] = useState(x.password)
  const [root, setRoot] = useState(x.root)
  const [tries, setTries] = useState(x.max_tries)
  return (
    <>
      <div className="divide-y divide-line">
        <Row label={t.server.ssh.passwordLogin}>
          <Seg
            options={[
              [t.server.ssh.on, true],
              [t.server.ssh.off, false],
            ]}
            value={password}
            onChange={setPassword}
          />
        </Row>
        <Row label={t.server.ssh.rootLogin}>
          <Seg options={ROOT.map(([l, v]) => [l, v])} value={root} onChange={setRoot} />
        </Row>
        <Row label={t.server.ssh.triesPerConnection}>
          <Num value={tries} label={t.server.ssh.triesPerConnection} onChange={setTries} />
        </Row>
      </div>
      <div className="mt-3 flex items-center justify-end gap-3">
        <Err m={save} />
        <span className="text-xs text-muted">{t.server.ssh.revertHint}</span>
        <Button
          disabled={save.isPending || x.revert_in != null}
          onClick={() => save.mutate({ action: 'ssh', password, root, max_tries: tries })}
        >
          {t.kit.apply}
        </Button>
      </div>
      <h3 className="mt-8 mb-2 text-xs font-medium">{t.server.ssh.rootKeys}</h3>
      <Table
        cols={[...t.server.ssh.cols, '']}
        rows={x.keys.map((k) => [
          k.kind,
          <span className="font-mono">{k.fingerprint}</span>,
          <span className="text-muted">{k.comment}</span>,
          <Small
            onClick={async () =>
              (await ask({
                ...t.server.ssh.confirmRemove(k.comment || k.fingerprint),
                action: t.server.ssh.remove,
              })) && remove.mutate({ action: 'key-remove', fingerprint: k.fingerprint })
            }
          >
            {t.server.ssh.remove}
          </Small>,
        ])}
      />
      <Err m={remove} />
    </>
  )
}

function activity(s: Security) {
  const fails = s.failed.reduce((n, f) => n + f.count, 0)
  const n = s.sessions.length
  return {
    key: 'acessos',
    title: t.server.activity.title,
    level: 'ok' as Level,
    state: t.server.activity.state(n, fails),
    body: <Activity s={s} />,
  }
}

function Activity({ s }: { s: Security }) {
  const act = useAct()
  const canBan = !!s.fail2ban?.active
  const banned = new Set(s.fail2ban?.banned.map((b) => b.ip))
  return (
    <>
      <h3 className="mb-2 text-xs font-medium">{t.server.activity.connectedNow}</h3>
      <Table
        cols={[...t.server.activity.cols, '']}
        rows={s.sessions.map((x) => [
          x.user,
          <span className="font-mono">{x.from || x.tty}</span>,
          <span className="text-muted">{x.since}</span>,
          <span className="flex gap-2 justify-end">
            <Small onClick={() => act.mutate({ action: 'kick', tty: x.tty })}>
              {t.server.activity.kick}
            </Small>
            {canBan && x.from && (
              <Small
                bad
                onClick={() =>
                  act
                    .mutateAsync({ action: 'ban', ip: x.from })
                    .then(() => act.mutate({ action: 'kick', tty: x.tty }))
                }
              >
                {t.server.activity.kickAndBan}
              </Small>
            )}
          </span>,
        ])}
      />
      <h3 className="mt-8 mb-2 text-xs font-medium">{t.server.activity.failed}</h3>
      <Table
        cols={[...t.server.activity.failedCols, '']}
        rows={s.failed.map((f) => [
          <span className="font-mono">{f.ip}</span>,
          f.count,
          <span className="font-mono text-muted">{f.users.slice(0, 4).join(', ')}</span>,
          banned.has(f.ip) ? (
            <span className="text-muted">{t.server.activity.bannedTag}</span>
          ) : canBan ? (
            <Small onClick={() => act.mutate({ action: 'ban', ip: f.ip })}>
              {t.server.activity.ban}
            </Small>
          ) : null,
        ])}
      />
      <Err m={act} />
    </>
  )
}

// ---------- small pieces

function Table({ cols, rows }: { cols: string[]; rows: ReactNode[][] }) {
  if (!rows.length) return <p className="text-xs text-muted">{t.kit.none}</p>
  return (
    <table className="w-full text-xs">
      <thead className="text-muted">
        <tr>
          {cols.map((c, i) => (
            <th
              key={i}
              className={`font-medium py-2 ${i === cols.length - 1 ? 'text-end' : 'text-start pe-4'}`}
            >
              {c}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {rows.map((r, i) => (
          <tr key={i} className="border-t border-line">
            {r.map((c, j) => (
              <td key={j} className={`py-2.5 pe-4 ${j === r.length - 1 ? 'text-end pe-0' : ''}`}>
                {c}
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  )
}

const Row = ({ label, children }: { label: string; children: ReactNode }) => (
  <div className="grid grid-cols-[10rem_1fr] gap-4 items-center py-3">
    <span className="text-xs font-medium">{label}</span>
    <div className="flex items-center gap-2 min-w-0">{children}</div>
  </div>
)

function Seg<T>({
  options,
  value,
  onChange,
}: {
  options: [string, T][]
  value: T
  onChange: (v: T) => void
}) {
  return (
    <div className="inline-flex rounded-full ring-1 ring-edge p-0.5 text-xs">
      {options.map(([label, v]) => (
        <button
          key={label}
          type="button"
          onClick={() => onChange(v)}
          className={`px-3 py-1 rounded-full cursor-pointer ${v === value ? 'bg-ink text-sand' : 'hover:bg-sand'}`}
        >
          {label}
        </button>
      ))}
    </div>
  )
}

const Num = ({
  value,
  label,
  onChange,
}: {
  value: number
  label: string
  onChange: (n: number) => void
}) => (
  <input
    type="number"
    min={1}
    value={value}
    aria-label={label}
    // An empty or out-of-range field keeps the last valid number instead of saving 0.
    onChange={(e) => e.target.value && e.target.validity.valid && onChange(Number(e.target.value))}
    className="w-20 rounded-lg px-3 py-1.5 font-mono text-xs bg-sand ring-1 ring-line outline-none focus:ring-ink"
  />
)

const Toggle = ({
  on,
  label,
  disabled,
  onChange,
}: {
  on: boolean
  label?: string
  disabled?: boolean
  onChange: (on: boolean) => void
}) => (
  <button
    type="button"
    role="switch"
    aria-checked={on}
    aria-label={label}
    disabled={disabled}
    onClick={() => onChange(!on)}
    className={`w-9 h-5 rounded-full relative shrink-0 cursor-pointer disabled:opacity-50 ${on ? 'bg-ok' : 'bg-edge'}`}
  >
    <span
      className={`absolute top-0.5 size-4 rounded-full bg-white ${on ? 'inset-e-0.5' : 'inset-s-0.5'}`}
    />
  </button>
)

const Small = ({
  bad,
  onClick,
  children,
}: {
  bad?: boolean
  onClick: () => void
  children: ReactNode
}) => (
  <button
    type="button"
    onClick={onClick}
    className={`px-3.5 py-1.5 rounded-full ring-1 ring-edge text-xs cursor-pointer hover:bg-sand ${bad ? 'text-bad' : ''}`}
  >
    {children}
  </button>
)

const Err = ({ m }: { m: { error: Error | null } }) =>
  m.error ? <p className="mt-2 text-xs text-bad whitespace-pre-wrap">{m.error.message}</p> : null
