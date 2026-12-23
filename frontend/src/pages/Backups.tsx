import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { api, json } from '../api'
import type { Backups as View } from '../bindings/Backups'
import type { BackupsPatch } from '../bindings/BackupsPatch'
import type { Target } from '../bindings/Target'
import { t } from '../i18n'
import { Backblaze, Bucket, Cloudflare } from '../ui/brands'
import { DbLogo } from '../ui/database'
import { Button, Choice, Copy, Input, Skeleton } from '../ui/kit'
import { Version } from '../ui/Version'
import { Status, group, heading, small } from './Server'

export const fetchBackups = (): Promise<View> => api('/api/backups').then((r) => r.json())

const PANEL = '_panel'
const ENGINES: Record<string, string> = {
  postgres: 'Postgres',
  mysql: 'MySQL',
  mariadb: 'MariaDB',
  mongodb: 'MongoDB',
  sqlite: 'SQLite',
}
const PROVIDERS = [
  ['Cloudflare R2', 'https://<account>.r2.cloudflarestorage.com', Cloudflare],
  ['Backblaze B2', 'https://s3.<region>.backblazeb2.com', Backblaze],
  ['S3', 'https://s3.<region>.amazonaws.com', Bucket],
] as const

const size = (b: number) => `${(b / 1e6).toFixed(b < 1e7 ? 1 : 0)} MB`
const when = (at: string) =>
  new Date(at).toLocaleString(t.locale, { dateStyle: 'short', timeStyle: 'short' })
const name = (key: string) => (key === PANEL ? t.backups.panel : key)

export function Backups() {
  const { data: b, error } = useQuery({
    queryKey: ['backups'],
    queryFn: fetchBackups,
    refetchInterval: (q) => (q.state.data?.running ? 2_000 : 10_000),
  })
  return (
    <div className="max-w-4xl mx-auto py-10 px-6">
      <Link to="/server" className="text-xs text-muted hover:text-ink">
        {t.backups.back}
      </Link>
      <h1 className="mt-3 font-display tracking-tight text-3xl font-bold">{t.backups.title}</h1>
      {error && <p className="mt-6 text-bad">{error.message}</p>}
      {!b && !error && (
        <div className="mt-10">
          <Skeleton rows={4} />
        </div>
      )}
      {b && (
        <div className="mt-2 grid grid-cols-1 md:grid-cols-[minmax(0,1fr)_minmax(0,1.3fr)] gap-6 items-start">
          <div>
            <h2 className={heading}>{t.backups.storeIn}</h2>
            <Store b={b} />
          </div>
          <div>
            <h2 className={heading}>{t.backups.what}</h2>
            <Targets b={b} />
          </div>
        </div>
      )}
      <Version className="mt-10 block ms-auto" />
    </div>
  )
}

function Store({ b }: { b: View }) {
  const queryClient = useQueryClient()
  const [f, setF] = useState({
    endpoint: b.endpoint,
    bucket: b.bucket,
    access_key: b.access_key,
    secret_key: '',
    at: b.at,
    keep: b.keep,
  })
  const [provider, setProvider] = useState(
    b.endpoint.includes('backblaze') ? 1 : b.endpoint.includes('amazonaws') ? 2 : 0,
  )
  const [tested, setTested] = useState(false)
  const set = (k: keyof typeof f) => (e: React.ChangeEvent<HTMLInputElement>) =>
    setF({ ...f, [k]: k === 'keep' ? Number(e.target.value) : e.target.value })
  const patch = (): BackupsPatch => ({
    ...f,
    tz: b.secret_hint == null ? Intl.DateTimeFormat().resolvedOptions().timeZone : b.tz,
  })
  const save = useMutation({
    mutationFn: (): Promise<View> =>
      api('/api/backups', { method: 'PUT', ...json(patch()) }).then((r) => r.json()),
    onSuccess: (v) => {
      queryClient.setQueryData(['backups'], v)
      setF({ ...f, secret_key: '' })
    },
  })
  const test = useMutation({
    mutationFn: () => api('/api/backups/test', { method: 'POST', ...json(patch()) }),
    onSuccess: () => setTested(true),
  })
  useEffect(() => setTested(false), [f])
  const err = save.error ?? test.error

  return (
    <form
      className="rounded-2xl bg-white ring-1 ring-line p-5 space-y-4"
      onSubmit={(e) => {
        e.preventDefault()
        save.mutate()
      }}
    >
      <div className="grid grid-cols-3 gap-2" role="radiogroup">
        {PROVIDERS.map(([label, , Mark], i) => (
          <Choice key={label} label={label} on={provider === i} onClick={() => setProvider(i)}>
            <Mark />
            {label.split(' ').at(-1)}
          </Choice>
        ))}
      </div>
      <Field label={t.backups.endpoint}>
        <Input
          type="url"
          className="font-mono"
          placeholder={PROVIDERS[provider][1]}
          value={f.endpoint}
          onChange={set('endpoint')}
        />
      </Field>
      <Field label={t.backups.bucket}>
        <Input className="font-mono" value={f.bucket} onChange={set('bucket')} />
      </Field>
      <Field label={t.backups.access}>
        <Input
          autoComplete="off"
          className="font-mono"
          value={f.access_key}
          onChange={set('access_key')}
        />
      </Field>
      <Field label={t.backups.secret}>
        <Input
          type="password"
          autoComplete="off"
          className="font-mono"
          placeholder={b.secret_hint ? `••••••••${b.secret_hint}` : ''}
          value={f.secret_key}
          onChange={set('secret_key')}
        />
      </Field>
      <Field label={t.backups.at}>
        <span className="flex items-center gap-3 text-sm text-muted">
          <Input type="time" className="w-28" value={f.at} onChange={set('at')} />
          {t.backups.keep}
          <Input
            type="number"
            min={1}
            max={365}
            className="w-20"
            value={f.keep}
            onChange={set('keep')}
          />
          {t.backups.copies}
        </span>
      </Field>
      {b.secret_hint != null && (
        <div>
          <span className="block mb-1 text-xs text-muted">{t.backups.key}</span>
          <p className="rounded-xl bg-run/10 ring-1 ring-run/40 p-4 text-sm">
            {t.backups.keyWarn[0]}
            <a href="/api/backups/key" download className="font-semibold underline">
              {t.backups.keyWarn[1]}
            </a>
            {t.backups.keyWarn[2]}
          </p>
        </div>
      )}
      {err && <p className="text-sm text-bad whitespace-pre-line break-words">{err.message}</p>}
      <div className="flex items-center gap-2 pt-1">
        <Button
          type="button"
          ghost
          className={small}
          disabled={test.isPending}
          onClick={() => test.mutate()}
        >
          {tested ? t.backups.tested : t.backups.test}
        </Button>
        <Button className={`${small} ms-auto`} disabled={save.isPending}>
          {t.backups.save}
        </Button>
      </div>
    </form>
  )
}

function Targets({ b }: { b: View }) {
  const queryClient = useQueryClient()
  const [open, setOpen] = useState<string>()
  const off = b.targets.filter((x) => !x.on).map((x) => x.key)
  const toggle = useMutation({
    mutationFn: (x: Target): Promise<View> =>
      api('/api/backups', {
        method: 'PUT',
        ...json({ off: x.on ? [...off, x.key] : off.filter((k) => k !== x.key) }),
      }).then((r) => r.json()),
    onSuccess: (v) => queryClient.setQueryData(['backups'], v),
  })
  const run = useMutation({
    mutationFn: () => api('/api/backups/run', { method: 'POST' }),
    onSuccess: () => queryClient.setQueryData(['backups'], { ...b, running: true }),
  })
  const hours = b.next && Math.max(1, Math.round((Date.parse(b.next) - Date.now()) / 3.6e6))
  return (
    <div className={group}>
      {b.targets.map((x) => {
        const failed = x.on && x.last && !x.last.ok
        const detail = [
          ENGINES[x.engine] ?? x.engine,
          ...(failed
            ? [`${t.backups.failed}: ${x.last!.body}`]
            : x.last
              ? [
                  (x.last.shrunk_from ? `${size(x.last.shrunk_from)} → ` : '') + size(x.last.bytes),
                  when(x.last.at),
                ]
              : [t.backups.never]),
        ].join(' · ')
        return (
          <div key={x.key}>
            <div className="px-5 py-3.5 flex items-center gap-3">
              {x.on && x.last ? (
                <Status level={!x.last.ok ? 'bad' : x.last.shrunk_from ? 'warn' : 'ok'} />
              ) : (
                <span className="size-6 shrink-0 rounded-full ring-1 ring-line" />
              )}
              <button
                type="button"
                onClick={() => setOpen(open === x.key ? undefined : x.key)}
                className="min-w-0 flex items-center gap-3 text-start cursor-pointer"
              >
                <span aria-hidden>
                  {x.key === PANEL ? (
                    <img src="/apple-touch-icon.png" alt="" className="size-6 rounded-md" />
                  ) : (
                    <DbLogo id={x.engine} />
                  )}
                </span>
                <span className={`font-medium whitespace-nowrap ${x.on ? '' : 'text-muted'}`}>
                  {name(x.key)}
                </span>
                <span className={`text-xs truncate ${failed ? 'text-bad' : 'text-muted'}`}>
                  {detail}
                </span>
              </button>
              <Switch
                on={x.on}
                label={name(x.key)}
                onClick={() => toggle.mutate(x)}
                className="ms-auto"
              />
            </div>
            {open === x.key && (
              <div className="px-5 pb-4">
                {failed && (
                  <p className="mb-3 text-xs text-bad whitespace-pre-wrap break-words">
                    {x.last!.body}
                  </p>
                )}
                <span className="block mb-1 text-xs text-muted">
                  {[
                    t.backups.restore,
                    ...(x.tested ? [t.backups.restores(when(x.tested))] : []),
                  ].join(' · ')}
                </span>
                <div className="flex items-center gap-2">
                  <code className="flex-1 min-w-0 rounded-lg bg-sand ring-1 ring-line px-3 py-2 text-xs break-all">
                    tatu task backup:restore app:{x.key}
                  </code>
                  <Copy text={`tatu task backup:restore app:${x.key}`} />
                </div>
              </div>
            )}
          </div>
        )
      })}
      <div className="px-5 py-3.5 flex items-center gap-3 bg-sand/40 rounded-b-2xl">
        <span className="text-xs text-muted">{hours ? t.backups.next(hours) : ''}</span>
        <Button
          ghost
          className={`${small} ms-auto`}
          disabled={!b.next || b.running || run.isPending}
          onClick={() => run.mutate()}
        >
          {b.running ? t.backups.running : t.backups.now}
        </Button>
      </div>
      {(toggle.error ?? run.error) && (
        <p className="px-5 py-3 text-sm text-bad">{(toggle.error ?? run.error)!.message}</p>
      )}
    </div>
  )
}

const Switch = ({
  on,
  label,
  onClick,
  className = '',
}: {
  on: boolean
  label: string
  onClick: () => void
  className?: string
}) => (
  <button
    type="button"
    role="switch"
    aria-checked={on}
    aria-label={label}
    onClick={onClick}
    className={`shrink-0 w-9 h-5 rounded-full p-0.5 cursor-pointer transition-colors ${on ? 'bg-ink' : 'bg-line'} ${className}`}
  >
    <span
      className={`block size-4 rounded-full bg-white transition-transform ${on ? 'translate-x-4' : ''}`}
    />
  </button>
)

const Field = ({ label, children }: { label: string; children: React.ReactNode }) => (
  <label className="block">
    <span className="block mb-1 text-xs text-muted">{label}</span>
    {children}
  </label>
)

/** The Server page's row: off, failing targets, or when the last copy was made. */
export function BackupsRow() {
  const { data: b } = useQuery({ queryKey: ['backups'], queryFn: fetchBackups })
  const failed = b?.targets.filter((x) => x.on && x.last && !x.last.ok) ?? []
  const last = b?.targets
    .map((x) => x.last?.at)
    .filter(Boolean)
    .sort()
    .pop()
  return (
    <Link to="/server/backups" className="px-5 py-3.5 flex items-center gap-3 hover:bg-sand/40">
      {b ? (
        <Status level={!b.next ? 'warn' : failed.length ? 'bad' : 'ok'} />
      ) : (
        <span className="size-6" />
      )}
      <span className="font-medium">{t.backups.title}</span>
      {b && (
        <span className={`text-xs truncate ${failed.length ? 'text-bad' : 'text-muted'}`}>
          {!b.next
            ? t.backups.off
            : failed.length
              ? t.backups.failing(failed.map((x) => name(x.key)).join(', '))
              : last
                ? when(last)
                : t.backups.never}
        </span>
      )}
      <span className="ms-auto text-muted rtl:-scale-x-100">▸</span>
    </Link>
  )
}
