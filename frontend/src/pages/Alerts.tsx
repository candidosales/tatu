import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { api, json } from '../api'
import type { Alerts as View } from '../bindings/Alerts'
import type { AlertsPatch } from '../bindings/AlertsPatch'
import type { Rule } from '../bindings/Rule'
import { t } from '../i18n'
import { Cloudflare, Mail, Resend, Slack, Webhook } from '../ui/brands'
import { Button, Copy, Input, Skeleton } from '../ui/kit'
import { Status, group, heading, small } from './Server'
import { Version } from '../ui/Version'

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
      {!a && !error && (
        <div className="mt-10">
          <Skeleton rows={4} />
        </div>
      )}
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
      <Version className="mt-10 block ms-auto" />
    </div>
  )
}

function Channel({ a }: { a: View }) {
  const queryClient = useQueryClient()
  const [on, setOn] = useState({
    email: !!a.recipient,
    slack: a.slack_hint != null,
    webhook: !!a.webhook_url,
  })
  const [f, setF] = useState({
    provider: a.provider,
    recipient: a.recipient,
    sender: a.sender,
    cloudflare_account: a.cloudflare_account,
    api_key: '',
    slack_url: '',
    webhook_url: a.webhook_url,
  })
  const [secret, setSecret] = useState<string>()
  const [sent, setSent] = useState(false)
  const set = (k: keyof typeof f) => (e: React.ChangeEvent<HTMLInputElement>) =>
    setF({ ...f, [k]: e.target.value })
  const save = useMutation({
    mutationFn: (): Promise<View> => {
      const patch: AlertsPatch = {
        provider: f.provider,
        recipient: on.email ? f.recipient : '',
        sender: f.sender,
        cloudflare_account: f.cloudflare_account,
        api_key: f.api_key,
        webhook_url: on.webhook ? f.webhook_url : '',
      }
      // A blank Slack field keeps the stored URL, which the panel never sees.
      if (!on.slack) patch.slack_url = ''
      else if (f.slack_url) patch.slack_url = f.slack_url
      return api('/api/alerts', { method: 'PUT', ...json(patch) }).then((r) => r.json())
    },
    onSuccess: (v) => {
      queryClient.setQueryData(['alerts'], v)
      setF({ ...f, api_key: '', slack_url: '' })
      if (v.webhook_secret) setSecret(v.webhook_secret)
    },
  })
  const test = useMutation({
    mutationFn: () => api('/api/alerts/test', { method: 'POST' }),
    onSuccess: () => setSent(true),
  })
  useEffect(() => setSent(false), [f, on])
  const err = save.error ?? test.error
  // Cloudflare answers 401/403 when the token lacks Email Sending: Edit.
  const cfDenied = f.provider === 'cloudflare' && /^email: 40[13]/m.test(test.error?.message ?? '')
  const errText = cfDenied
    ? err?.message
        .split('\n')
        .filter((l) => !l.startsWith('email: 40'))
        .join('\n')
    : err?.message
  const section = (
    k: keyof typeof on,
    icon: React.ReactNode,
    label: string,
    body: React.ReactNode,
  ) => (
    <div className="py-4 first:pt-0">
      <div className="flex items-center gap-3">
        {icon}
        <span className="font-medium">{label}</span>
        <Switch
          on={on[k]}
          label={label}
          onClick={() => setOn({ ...on, [k]: !on[k] })}
          className="ms-auto"
        />
      </div>
      {on[k] && <div className="mt-3 space-y-4">{body}</div>}
    </div>
  )

  return (
    <form
      className="rounded-2xl bg-white ring-1 ring-line p-5"
      onSubmit={(e) => {
        e.preventDefault()
        save.mutate()
      }}
    >
      <div className="divide-y divide-line">
        {section(
          'email',
          <Mail />,
          t.alerts.email,
          <>
            <div className="grid grid-cols-2 gap-2" role="radiogroup">
              {(['resend', 'cloudflare'] as const).map((p) => (
                <button
                  key={p}
                  type="button"
                  role="radio"
                  aria-checked={f.provider === p}
                  onClick={() => setF({ ...f, provider: p })}
                  className={`flex items-center gap-2 rounded-xl p-3 text-start font-medium cursor-pointer ${f.provider === p ? 'ring-2 ring-ink' : 'ring-1 ring-line text-muted'}`}
                >
                  {p === 'resend' ? <Resend /> : <Cloudflare />}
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
            {f.provider === 'cloudflare' && !(a.provider === 'cloudflare' && a.key_hint) && (
              <ol className="rounded-xl bg-sand ring-1 ring-line p-4 space-y-3 text-xs">
                {t.alerts.cfSteps.map((s, i) => (
                  <li key={i} className="flex items-center gap-3">
                    <span className="size-5 shrink-0 rounded-full bg-ink text-sand grid place-items-center text-[11px]">
                      {i + 1}
                    </span>
                    <span>{i === 0 ? <CfLink>{s}</CfLink> : <Chips text={s} />}</span>
                  </li>
                ))}
              </ol>
            )}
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
          </>,
        )}
        {section(
          'slack',
          <Slack />,
          'Slack',
          <Field label={t.alerts.slackUrl}>
            <Input
              type="password"
              autoComplete="off"
              className="font-mono"
              placeholder={
                a.slack_hint
                  ? `https://hooks.slack.com/••••${a.slack_hint}`
                  : 'https://hooks.slack.com/services/…'
              }
              value={f.slack_url}
              onChange={set('slack_url')}
            />
          </Field>,
        )}
        {section(
          'webhook',
          <Webhook />,
          'Webhook',
          <>
            <Field label="URL">
              <Input
                type="url"
                className="font-mono"
                placeholder="https://"
                value={f.webhook_url}
                onChange={set('webhook_url')}
              />
            </Field>
            {secret && (
              <div>
                <span className="block mb-1 text-xs text-muted">{t.alerts.secret}</span>
                <div className="flex items-center gap-2">
                  <code className="flex-1 min-w-0 rounded-lg bg-sand ring-1 ring-line px-3 py-2 text-xs break-all">
                    {secret}
                  </code>
                  <Copy text={secret} />
                </div>
                <span className="block mt-1 text-xs text-run">{t.alerts.once}</span>
              </div>
            )}
          </>,
        )}
      </div>
      <div className="pt-4 space-y-4 border-t border-line">
        {cfDenied && (
          <div className="rounded-xl ring-1 ring-bad/40 bg-bad/5 p-3 text-xs space-y-2">
            <p className="text-bad font-medium">{t.alerts.cfDenied}</p>
            <p>
              <Chips text={t.alerts.cfNeeds} />
            </p>
            <CfLink>{t.alerts.cfNew}</CfLink>
          </div>
        )}
        {errText && <p className="text-sm text-bad whitespace-pre-line break-words">{errText}</p>}
        <div className="flex items-center gap-2">
          <Button
            type="button"
            ghost
            className={small}
            disabled={test.isPending || !(a.recipient || a.slack_hint || a.webhook_url)}
            onClick={() => test.mutate()}
          >
            {sent ? t.alerts.sent : t.alerts.test}
          </Button>
          <Button className={`${small} ms-auto`} disabled={save.isPending}>
            {t.alerts.save}
          </Button>
        </div>
      </div>
    </form>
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

const CfLink = ({ children }: { children: React.ReactNode }) => (
  <a
    href="https://dash.cloudflare.com/?to=/:account/api-tokens/create"
    target="_blank"
    rel="noreferrer"
    className="font-medium underline underline-offset-2"
  >
    {children} ↗
  </a>
)

// `[x]` in a translation renders as a chip naming a Cloudflare dashboard control.
const Chips = ({ text }: { text: string }) =>
  text.split(/\[(.+?)\]/).map((p, i) =>
    i % 2 ? (
      <span
        key={i}
        className="rounded-md bg-white ring-1 ring-line px-1.5 py-0.5 font-mono text-[11px] whitespace-nowrap"
      >
        {p}
      </span>
    ) : (
      p
    ),
  )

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
                if (!e.target.value || !e.target.validity.valid) e.target.value = String(a[field])
                else if (v !== a[field]) onSave({ [field]: v })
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
      <Switch
        on={r.on}
        label={t.alerts.rules[r.key]}
        onClick={() => onSave({ off: r.on ? [...off, r.key] : off.filter((k) => k !== r.key) })}
        className="ms-auto"
      />
    </div>
  )
}

/** The Server page's row: where alerts go and what fires now. */
export function AlertsRow() {
  const { data: a } = useQuery({ queryKey: ['alerts'], queryFn: fetchAlerts })
  if (!a)
    return (
      <div className="px-5 py-3.5 flex items-center gap-3">
        <span className="size-6" />
        <span className="font-medium">{t.alerts.title}</span>
      </div>
    )
  const firing = a.rules.filter((r) => r.on && r.firing.length).length
  const to = [a.recipient, a.slack_hint != null && 'Slack', a.webhook_url && 'Webhook']
    .filter(Boolean)
    .join(' · ')
  return (
    <Link to="/server/alerts" className="px-5 py-3.5 flex items-center gap-3 hover:bg-sand/40">
      <Status level={!to ? 'warn' : firing ? 'bad' : 'ok'} />
      <span className="font-medium">{t.alerts.title}</span>
      <span className="text-xs text-muted truncate">
        {to ? `${to}${firing ? ` · ${t.alerts.firing(firing)}` : ''}` : t.alerts.off}
      </span>
      <span className="ms-auto text-muted rtl:-scale-x-100">▸</span>
    </Link>
  )
}
