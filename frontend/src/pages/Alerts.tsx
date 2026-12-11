import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { api, json } from '../api'
import type { Alerts as View } from '../bindings/Alerts'
import type { AlertsPatch } from '../bindings/AlertsPatch'
import type { Rule } from '../bindings/Rule'
import { t } from '../i18n'
import { Button, Input } from '../ui/kit'
import { Status, group, heading, small } from './Server'

export const fetchAlerts = (): Promise<View> => api('/api/alerts').then((r) => r.json())

export function Alerts() {
  const queryClient = useQueryClient()
  const { data: a, error } = useQuery({
    queryKey: ['alerts'],
    queryFn: fetchAlerts,
    refetchInterval: 10_000,
  })
  const save = useMutation({
    mutationFn: (patch: AlertsPatch): Promise<View> =>
      api('/api/alerts', { method: 'PUT', ...json(patch) }).then((r) => r.json()),
    onSuccess: (v) => queryClient.setQueryData(['alerts'], v),
  })

  return (
    <div className="max-w-4xl mx-auto py-10 px-6">
      <Link to="/server" className="text-xs text-muted hover:text-ink">
        {t.alerts.back}
      </Link>
      <div className="mt-3 flex items-baseline gap-4">
        <h1 className="font-display tracking-tight text-3xl font-bold">{t.alerts.title}</h1>
        {a && <span className="text-xs text-muted">{t.alerts.every(a.every_secs)}</span>}
      </div>
      {error && <p className="mt-6 text-bad">{error.message}</p>}
      {a && (
        <div className="mt-2 grid grid-cols-1 md:grid-cols-[minmax(0,1fr)_minmax(0,1.3fr)] gap-6 items-start">
          <div>
            <h2 className={heading}>{t.alerts.sendTo}</h2>
            <Channel a={a} />
          </div>
          <div>
            <h2 className={heading}>{t.alerts.when}</h2>
            <div className={group}>
              {a.rules.map((r) => (
                <RuleRow
                  key={r.key}
                  r={r}
                  a={a}
                  onSave={(patch) => save.mutate(patch)}
                  off={a.rules.filter((x) => !x.on).map((x) => x.key)}
                />
              ))}
            </div>
            {save.error && <p className="mt-3 text-sm text-bad">{save.error.message}</p>}
          </div>
        </div>
      )}
    </div>
  )
}

function Channel({ a }: { a: View }) {
  const queryClient = useQueryClient()
  const [f, setF] = useState({
    provider: a.provider,
    recipient: a.recipient,
    sender: a.sender,
    cloudflare_account: a.cloudflare_account,
    api_key: '',
  })
  const [sent, setSent] = useState(false)
  const set = (k: keyof typeof f) => (e: React.ChangeEvent<HTMLInputElement>) =>
    setF({ ...f, [k]: e.target.value })
  const save = useMutation({
    mutationFn: (): Promise<View> =>
      api('/api/alerts', { method: 'PUT', ...json(f) }).then((r) => r.json()),
    onSuccess: (v) => {
      queryClient.setQueryData(['alerts'], v)
      setF({ ...f, api_key: '' })
    },
  })
  const test = useMutation({
    mutationFn: () => api('/api/alerts/test', { method: 'POST' }),
    onSuccess: () => setSent(true),
  })
  useEffect(() => setSent(false), [f])
  const err = save.error ?? test.error

  return (
    <form
      className="rounded-2xl bg-white ring-1 ring-line p-5 space-y-4"
      onSubmit={(e) => {
        e.preventDefault()
        save.mutate()
      }}
    >
      <div className="grid grid-cols-2 gap-2" role="radiogroup">
        {(['resend', 'cloudflare'] as const).map((p) => (
          <button
            key={p}
            type="button"
            role="radio"
            aria-checked={f.provider === p}
            onClick={() => setF({ ...f, provider: p })}
            className={`rounded-xl p-3 text-left font-medium cursor-pointer ${f.provider === p ? 'ring-2 ring-ink' : 'ring-1 ring-line text-muted'}`}
          >
            {p === 'resend' ? 'Resend' : 'Cloudflare'}
          </button>
        ))}
      </div>
      <Field label={t.alerts.to}>
        <Input type="email" value={f.recipient} onChange={set('recipient')} />
      </Field>
      <Field label={t.alerts.from}>
        <Input type="email" value={f.sender} onChange={set('sender')} />
      </Field>
      {f.provider === 'cloudflare' && (
        <Field label={t.alerts.account}>
          <Input
            className="font-mono"
            value={f.cloudflare_account}
            onChange={set('cloudflare_account')}
          />
        </Field>
      )}
      <Field label={t.alerts.key}>
        <Input
          type="password"
          autoComplete="off"
          className="font-mono"
          placeholder={a.key_hint ? `••••••••${a.key_hint}` : ''}
          value={f.api_key}
          onChange={set('api_key')}
        />
      </Field>
      {err && <p className="text-sm text-bad whitespace-pre-line">{err.message}</p>}
      <div className="flex items-center gap-2">
        <Button
          type="button"
          ghost
          className={small}
          disabled={test.isPending || !a.recipient}
          onClick={() => test.mutate()}
        >
          {sent ? t.alerts.sent : t.alerts.test}
        </Button>
        <Button className={`${small} ml-auto`} disabled={save.isPending}>
          {t.alerts.save}
        </Button>
      </div>
    </form>
  )
}

const Field = ({ label, children }: { label: string; children: React.ReactNode }) => (
  <label className="block">
    <span className="block mb-1 text-xs text-muted">{label}</span>
    {children}
  </label>
)

function RuleRow({
  r,
  a,
  off,
  onSave,
}: {
  r: Rule
  a: View
  off: string[]
  onSave: (patch: AlertsPatch) => void
}) {
  const field = r.key === 'cpu' ? 'cpu_pct' : r.key === 'memory' ? 'mem_pct' : undefined
  const limit = field && a[field]
  const level = r.firing.length ? 'bad' : limit && r.now != null && r.now >= limit ? 'warn' : 'ok'
  const now = r.now != null ? t.alerts.now(r.now) : ''
  return (
    <div className="px-5 py-3.5 flex items-center gap-3">
      {r.on ? (
        <Status level={level} />
      ) : (
        <span className="size-6 shrink-0 rounded-full ring-1 ring-line" />
      )}
      <span className={`font-medium whitespace-nowrap ${r.on ? '' : 'text-muted'}`}>
        {t.alerts.rules[r.key]}
      </span>
      <span className="min-w-0 text-xs text-muted flex items-center gap-1.5">
        {field ? (
          <>
            {t.alerts.over}
            <input
              key={a[field]}
              type="number"
              min={1}
              max={100}
              defaultValue={a[field]}
              aria-label={t.alerts.rules[r.key]}
              onBlur={(e) => {
                const v = Number(e.target.value)
                if (v !== a[field]) onSave({ [field]: v })
              }}
              className="w-14 h-7 rounded-lg bg-white ring-1 ring-line text-center text-ink outline-none focus:ring-ink"
            />
            % {now}
          </>
        ) : r.firing.length ? (
          <span className="truncate" title={r.firing.join(', ')}>
            {r.firing.filter(Boolean).join(', ')}
          </span>
        ) : r.key === 'disk' ? (
          `${t.alerts.over} 95% ${now}`
        ) : (
          ''
        )}
      </span>
      <button
        role="switch"
        aria-checked={r.on}
        aria-label={t.alerts.rules[r.key]}
        onClick={() => onSave({ off: r.on ? [...off, r.key] : off.filter((k) => k !== r.key) })}
        className={`ml-auto shrink-0 w-9 h-5 rounded-full p-0.5 cursor-pointer transition-colors ${r.on ? 'bg-ink' : 'bg-line'}`}
      >
        <span
          className={`block size-4 rounded-full bg-white transition-transform ${r.on ? 'translate-x-4' : ''}`}
        />
      </button>
    </div>
  )
}

/** The Server page's row: where alerts go and what fires now. */
export function AlertsRow() {
  const { data: a } = useQuery({ queryKey: ['alerts'], queryFn: fetchAlerts })
  if (!a) return null
  const firing = a.rules.filter((r) => r.on && r.firing.length).length
  return (
    <Link to="/server/alerts" className="px-5 py-3.5 flex items-center gap-3 hover:bg-sand/40">
      <Status level={!a.recipient ? 'warn' : firing ? 'bad' : 'ok'} />
      <span className="font-medium">{t.alerts.title}</span>
      <span className="text-xs text-muted truncate">
        {a.recipient
          ? `${a.recipient}${firing ? ` · ${t.alerts.firing(firing)}` : ''}`
          : t.alerts.off}
      </span>
      <span className="ml-auto text-muted">▸</span>
    </Link>
  )
}
