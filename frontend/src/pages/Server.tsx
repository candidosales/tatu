import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useEffect, useRef, useState, type ReactNode } from 'react'
import { api, connectGitHub, fetchGitHub, fetchGitLab, json } from '../api'
import type { Port } from '../bindings/Port'
import type { Security } from '../bindings/Security'
import { t } from '../i18n'
import { GitLabConnect } from '../ui/gitlab'
import { Button, Input } from '../ui/kit'

type Level = 'ok' | 'warn' | 'bad'
type Action = { action: string } & Record<string, unknown>

const exposed = (p: Port) => p.reach !== 'local' && p.reach !== 'blocked' && !p.expected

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
    refetchInterval: (q) => (q.state.data?.ssh.revert_in != null ? 2000 : false),
  })
  const [open, setOpen] = useState<string>()
  const [rebooting, setRebooting] = useState(false)

  const items =
    s &&
    [ports(s), updates(s, () => setRebooting(true)), fail2ban(s), ssh(s), activity(s)].sort(
      (a, b) => rank(a.level) - rank(b.level),
    )

  return (
    <div className="max-w-3xl mx-auto py-10 px-6">
      <Link to="/" className="text-xs text-muted hover:text-ink">
        {t.nav.back}
      </Link>
      <div className="mt-3 flex items-baseline gap-4">
        <h1 className="font-serif text-3xl font-semibold">{t.server.title}</h1>
        <span className="text-xs text-muted">{s?.os}</span>
      </div>
      {rebooting && <Rebooting />}
      {!rebooting && error && <p className="mt-6 text-bad">{error.message}</p>}
      {s?.ssh.revert_in != null && <Pending seconds={s.ssh.revert_in} />}
      <div className={`mt-8 space-y-3 ${rebooting ? 'hidden' : ''}`}>
        {items?.map((it) => (
          <section key={it.key} className="rounded-2xl bg-white ring-1 ring-line">
            <button
              onClick={() => setOpen(open === it.key ? undefined : it.key)}
              className={`w-full px-5 py-4 flex items-center gap-3 text-left cursor-pointer ${open === it.key ? 'border-b border-line' : ''}`}
            >
              <Status level={it.level} />
              <span className="font-medium">{it.title}</span>
              <span className="text-xs text-muted truncate">{it.state}</span>
              <span className="ml-auto text-muted">{open === it.key ? '▾' : '▸'}</span>
            </button>
            {open === it.key && <div className="px-5 py-4">{it.body}</div>}
          </section>
        ))}
        <GitHubCard />
        <GitLabCard />
      </div>
    </div>
  )
}

function GitHubCard() {
  const { data: gh } = useQuery({ queryKey: ['github'], queryFn: fetchGitHub })
  if (!gh) return null
  return (
    <section className="rounded-2xl bg-white ring-1 ring-line px-5 py-4 flex items-center gap-3">
      <Status level={gh.connected ? 'ok' : 'warn'} />
      <span className="font-medium">GitHub</span>
      <span className="text-xs text-muted">
        {gh.connected ? t.server.github.connected : t.server.github.notConnected}
      </span>
      <span className="ml-auto">
        {gh.manage_url ? (
          <a href={gh.manage_url} target="_blank" rel="noreferrer" className="text-xs underline">
            {t.server.github.manage}
          </a>
        ) : (
          <Button ghost onClick={() => void connectGitHub()}>
            {t.server.github.connect}
          </Button>
        )}
      </span>
    </section>
  )
}

function GitLabCard() {
  const queryClient = useQueryClient()
  const { data: gl } = useQuery({ queryKey: ['gitlab'], queryFn: fetchGitLab })
  const [open, setOpen] = useState(false)
  const off = useMutation({
    mutationFn: () => api('/api/gitlab', { method: 'DELETE' }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['gitlab'] }),
  })
  if (!gl) return null
  return (
    <section className="rounded-2xl bg-white ring-1 ring-line">
      <div className="px-5 py-4 flex items-center gap-3">
        <Status level={gl.connected ? 'ok' : 'warn'} />
        <span className="font-medium">GitLab</span>
        <span className="text-xs text-muted">
          {gl.connected
            ? `@${gl.username} · ${gl.base_url?.replace(/^https?:\/\//, '')}`
            : t.server.github.notConnected}
        </span>
        <span className="ml-auto">
          {gl.connected ? (
            <Button
              ghost
              disabled={off.isPending}
              onClick={() => confirm(t.gitlab.confirmDisconnect) && off.mutate()}
            >
              {t.gitlab.disconnect}
            </Button>
          ) : (
            <Button ghost onClick={() => setOpen(!open)}>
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

function Status({ level }: { level: Level }) {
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
    level: (bad.length ? 'bad' : s.ufw === 'active' ? 'ok' : 'warn') as Level,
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
            exposed(p) ? (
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

function updates(s: Security, onReboot: () => void) {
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
    body: <Updates s={s} onReboot={onReboot} />,
  }
}

function Updates({ s, onReboot }: { s: Security; onReboot: () => void }) {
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
    void follow('GET')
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
              className="ml-auto !w-36 !py-2 font-mono"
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
            <Button ghost className="ml-auto" onClick={() => setAsking(true)}>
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
      <span className="size-2.5 rounded-full bg-run animate-pulse" />
      {t.server.reboot.rebooting}
      <span className="ml-auto font-mono text-xs text-muted">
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
            disabled={enable.isPending}
            onChange={(on) => enable.mutate({ action: 'f2b-enable', on })}
          />
        </Row>
        <Row label={t.server.fail2ban.tries}>
          <Num value={retry} onChange={setRetry} />
          <span className="text-xs text-muted">{t.server.fail2ban.in}</span>
          <Num value={find} onChange={setFind} />
          <span className="text-xs text-muted">{t.server.fail2ban.min}</span>
        </Row>
        <Row label={t.server.fail2ban.banFor}>
          {!forever && (
            <>
              <Num value={ban} onChange={setBan} />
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
          <Num value={tries} onChange={setTries} />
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
            onClick={() =>
              confirm(t.server.ssh.confirmRemove(k.comment || k.fingerprint)) &&
              remove.mutate({ action: 'key-remove', fingerprint: k.fingerprint })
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
            <th key={i} className="text-left font-medium py-2 pr-4">
              {c}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {rows.map((r, i) => (
          <tr key={i} className="border-t border-line">
            {r.map((c, j) => (
              <td key={j} className={`py-2.5 pr-4 ${j === r.length - 1 ? 'text-right pr-0' : ''}`}>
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
    <div className="inline-flex rounded-full ring-1 ring-[#d8cdbb] p-0.5 text-xs">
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

const Num = ({ value, onChange }: { value: number; onChange: (n: number) => void }) => (
  <input
    type="number"
    min={1}
    value={value}
    onChange={(e) => onChange(Number(e.target.value))}
    className="w-20 rounded-lg px-3 py-1.5 font-mono text-xs bg-sand ring-1 ring-line outline-none focus:ring-ink"
  />
)

const Toggle = ({
  on,
  disabled,
  onChange,
}: {
  on: boolean
  disabled?: boolean
  onChange: (on: boolean) => void
}) => (
  <button
    type="button"
    role="switch"
    aria-checked={on}
    disabled={disabled}
    onClick={() => onChange(!on)}
    className={`w-9 h-5 rounded-full relative shrink-0 cursor-pointer disabled:opacity-50 ${on ? 'bg-ok' : 'bg-[#d8cdbb]'}`}
  >
    <span
      className={`absolute top-0.5 size-4 rounded-full bg-white ${on ? 'right-0.5' : 'left-0.5'}`}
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
    className={`px-3.5 py-1.5 rounded-full ring-1 ring-[#d8cdbb] text-xs cursor-pointer hover:bg-sand ${bad ? 'text-bad' : ''}`}
  >
    {children}
  </button>
)

const Err = ({ m }: { m: { error: Error | null } }) =>
  m.error ? <p className="mt-2 text-xs text-bad whitespace-pre-wrap">{m.error.message}</p> : null
