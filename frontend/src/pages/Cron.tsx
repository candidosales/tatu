import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { ago, api, json } from '../api'
import type { CronJob } from '../bindings/CronJob'
import type { CronJobs } from '../bindings/CronJobs'
import type { CronParams } from '../bindings/CronParams'
import type { CronPreview } from '../bindings/CronPreview'
import { t } from '../i18n'
import { Button, Input, Skeleton } from '../ui/kit'
import { useApp } from './AppPage'

// Chrome leaves UTC out of the list.
const zones = ['UTC', ...Intl.supportedValuesOf('timeZone')]
const here = Intl.DateTimeFormat().resolvedOptions().timeZone
const pad = (n: string) => n.padStart(2, '0')
const num = /^\d+$/

/** `20 7 * * *` → "todo dia 07:20"; anything else shows as typed. */
function describe(schedule: string): string {
  const [m, h, dom, mon, dow, ...rest] = schedule.trim().split(/\s+/)
  if (rest.length || mon !== '*') return schedule
  const every = m.match(/^\*(?:\/(\d+))?$/)
  if (every && h === '*' && dom === '*' && dow === '*') return t.cron.everyMin(every[1] ?? '1')
  if (!num.test(m)) return schedule
  if (h === '*' && dom === '*' && dow === '*') return t.cron.hourly(pad(m))
  if (!num.test(h)) return schedule
  const at = `${pad(h)}:${pad(m)}`
  if (dom === '*' && dow === '*') return t.cron.daily(at)
  if (dom === '*' && /^[0-7]$/.test(dow)) return t.cron.weekly(t.cron.days[Number(dow) % 7], at)
  if (num.test(dom) && dow === '*') return t.cron.monthly(dom, at)
  return schedule
}

const presets = (s: string) => {
  const [m, h] = s.trim().split(/\s+/)
  const mm = num.test(m) ? m : '0'
  const hh = num.test(h) ? h : '7'
  return [
    ['*/15 * * * *', t.cron.presets[0]],
    [`${mm} * * * *`, t.cron.presets[1]],
    [`${mm} ${hh} * * *`, t.cron.presets[2]],
    [`${mm} ${hh} * * 1`, t.cron.presets[3]],
    [`${mm} ${hh} 1 * *`, t.cron.presets[4]],
  ]
}

const took = (ms: number) => (ms < 1000 ? `${ms} ms` : `${(ms / 1000).toFixed(1)} s`)

const blank = (): CronParams => ({
  title: '',
  path: '',
  schedule: '0 7 * * *',
  timezone: here,
  enabled: true,
})

const params = (j: CronJob): CronParams => ({
  title: j.title,
  path: j.path,
  schedule: j.schedule,
  timezone: j.timezone,
  enabled: j.enabled,
})

export function Cron() {
  const { slug } = useApp()
  const queryClient = useQueryClient()
  const [open, setOpen] = useState<number | 'new'>()
  const { data } = useQuery({
    queryKey: ['cron', slug],
    queryFn: (): Promise<CronJobs> => api(`/api/apps/${slug}/cron`).then((r) => r.json()),
    refetchInterval: 5000,
  })
  const seen = useRef<Set<number>>(undefined)
  const fresh = (id: number) => !!seen.current && !seen.current.has(id)
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['cron', slug] })
  const toggle = useMutation({
    mutationFn: (j: CronJob) =>
      api(`/api/cron/${j.id}`, { method: 'PUT', ...json({ ...params(j), enabled: !j.enabled }) }),
    onSuccess: refresh,
  })
  if (!data) return <Skeleton />
  // Runs from the first load don't animate in; later ones land once, on mount.
  seen.current ??= new Set(data.jobs.flatMap((j) => j.runs.map((r) => r.id)))

  return (
    <div>
      <div className="flex items-center mb-3">
        <span className="text-xs text-muted">{t.cron.count(data.jobs.length)}</span>
        <Button className="ms-auto" ghost onClick={() => setOpen('new')}>
          {t.cron.add}
        </Button>
      </div>
      <section className="rounded-2xl bg-white ring-1 ring-line divide-y divide-line">
        {open === 'new' && (
          <div className="p-5 animate-unfold">
            <Form
              target={data.target}
              start={blank()}
              onDone={() => setOpen(undefined)}
              save={(p) => api(`/api/apps/${slug}/cron`, { method: 'POST', ...json(p) })}
            />
          </div>
        )}
        {data.jobs.length === 0 && open !== 'new' && (
          <p className="p-5 text-sm text-muted">{t.cron.none}</p>
        )}
        {data.jobs.map((j) => (
          <div key={j.id}>
            <div
              role="button"
              tabIndex={0}
              aria-expanded={open === j.id}
              onClick={() => setOpen(open === j.id ? undefined : j.id)}
              onKeyDown={(e) => {
                if (e.key !== 'Enter' && e.key !== ' ') return
                e.preventDefault()
                setOpen(open === j.id ? undefined : j.id)
              }}
              className="flex items-center gap-4 px-5 py-3.5 cursor-pointer hover:bg-sand/40"
            >
              <span
                className={`text-muted w-3 transition-transform duration-200 ease-(--ease-out) ${open === j.id ? 'rotate-90' : 'rtl:-scale-x-100'}`}
              >
                ▸
              </span>
              <span className={`flex-1 truncate ${j.enabled ? '' : 'text-muted'}`}>{j.title}</span>
              <span className="text-xs text-muted">{describe(j.schedule)}</span>
              <span className="hidden sm:flex gap-1 w-[11.5rem] justify-end">
                {[...j.runs].reverse().map((r) => (
                  <span
                    key={r.id}
                    title={`${r.status ?? '—'} · ${ago(r.created_at)} · ${took(r.ms)}`}
                    className={`size-2.5 rounded-sm ${r.ok ? 'bg-ok' : 'bg-bad'} ${fresh(r.id) ? 'animate-land' : ''}`}
                  />
                ))}
              </span>
              <label className="flex cursor-pointer" onClick={(e) => e.stopPropagation()}>
                <input
                  type="checkbox"
                  className="peer sr-only"
                  aria-label={j.title}
                  checked={j.enabled}
                  disabled={toggle.isPending}
                  onChange={() => toggle.mutate(j)}
                />
                <span className="w-9 h-5 rounded-full bg-line peer-checked:bg-ok peer-focus-visible:ring-2 ring-ink relative after:absolute after:top-0.5 after:inset-s-0.5 peer-checked:after:inset-s-4.5 after:size-4 after:rounded-full after:bg-white after:transition-all" />
              </label>
            </div>
            {open === j.id && (
              <div className="px-5 pb-5 animate-unfold">
                <Form
                  key={j.id}
                  job={j}
                  target={data.target}
                  start={params(j)}
                  onDone={refresh}
                  onDelete={() => setOpen(undefined)}
                  fresh={fresh}
                  save={(p) => api(`/api/cron/${j.id}`, { method: 'PUT', ...json(p) })}
                />
              </div>
            )}
          </div>
        ))}
      </section>
    </div>
  )
}

function Form({
  job,
  target,
  start,
  save,
  onDone,
  onDelete,
  fresh = () => false,
}: {
  job?: CronJob
  target: string | null
  start: CronParams
  save: (p: CronParams) => Promise<Response>
  onDone: () => void
  onDelete?: () => void
  fresh?: (id: number) => boolean
}) {
  const { slug } = useApp()
  const queryClient = useQueryClient()
  const [form, setForm] = useState(start)
  const [sure, setSure] = useState(false)
  const edit = (patch: Partial<CronParams>) => setForm({ ...form, ...patch })
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['cron', slug] })
  const preview = useQuery({
    queryKey: ['cron-preview', form.schedule, form.timezone],
    queryFn: (): Promise<CronPreview> =>
      api(
        `/api/cron/preview?${new URLSearchParams({ schedule: form.schedule, timezone: form.timezone })}`,
      ).then((r) => r.json()),
    retry: false,
  })
  const submit = useMutation({
    mutationFn: () => save(job ? { ...form, enabled: job.enabled } : form),
    onSuccess: () => {
      void refresh()
      onDone()
    },
  })
  // The newest run id when "run now" was pressed; busy until a newer one lands.
  const [waitingOn, setWaitingOn] = useState<number | null>()
  const busy = waitingOn !== undefined && (job?.runs[0]?.id ?? null) === waitingOn
  const run = useMutation({
    mutationFn: () => api(`/api/cron/${job!.id}/run`, { method: 'POST' }),
    onMutate: () => setWaitingOn(job?.runs[0]?.id ?? null),
    onSuccess: () => setTimeout(refresh, 1000),
    onError: () => setWaitingOn(undefined),
  })
  const remove = useMutation({
    mutationFn: () => api(`/api/cron/${job!.id}`, { method: 'DELETE' }),
    onSuccess: () => {
      void refresh()
      onDelete?.()
    },
  })
  const when = (iso: string) =>
    new Date(iso).toLocaleString(t.locale, {
      timeZone: form.timezone,
      weekday: 'short',
      day: 'numeric',
      month: 'short',
      hour: '2-digit',
      minute: '2-digit',
    })
  const error = submit.error ?? run.error ?? remove.error
  const last = job?.runs[0]

  return (
    <form
      className="space-y-4 text-sm"
      onSubmit={(e) => {
        e.preventDefault()
        submit.mutate()
      }}
    >
      <label className="block text-xs text-muted">
        {t.cron.title}
        <Input
          className="mt-1 text-sm text-ink"
          value={form.title}
          onChange={(e) => edit({ title: e.target.value })}
        />
      </label>
      <label className="block text-xs text-muted">
        {t.cron.path}
        <div className="mt-1 flex items-center rounded-xl bg-white ring-1 ring-line focus-within:ring-ink">
          <span className="ps-4 font-mono text-xs text-muted">{target ?? t.cron.noPort}</span>
          <input
            className="flex-1 bg-transparent px-1 py-3 pe-4 outline-none font-mono text-xs text-ink"
            placeholder="/…"
            value={form.path}
            onChange={(e) => edit({ path: e.target.value })}
          />
        </div>
      </label>
      <div className="grid grid-cols-[1fr_14rem] gap-3">
        <label className="block text-xs text-muted">
          crontab
          <Input
            className="mt-1 font-mono text-xs text-ink"
            value={form.schedule}
            onChange={(e) => edit({ schedule: e.target.value })}
          />
        </label>
        <label className="block text-xs text-muted">
          {t.cron.timezone}
          <select
            className="mt-1 w-full rounded-xl bg-white ring-1 ring-line px-3 py-3 text-xs text-ink outline-none focus:ring-ink"
            value={form.timezone}
            onChange={(e) => edit({ timezone: e.target.value })}
          >
            {zones.map((z) => (
              <option key={z}>{z}</option>
            ))}
          </select>
        </label>
      </div>
      <div className="flex flex-wrap gap-2">
        {presets(form.schedule).map(([s, label]) => (
          <button
            key={label}
            type="button"
            onClick={() => edit({ schedule: s })}
            className={`px-3 py-1 rounded-full text-xs ring-1 cursor-pointer ${form.schedule === s ? 'bg-ink text-sand ring-ink' : 'ring-line hover:bg-sand/60'}`}
          >
            {label}
          </button>
        ))}
      </div>
      <p>
        {preview.error ? (
          <span className="text-bad">{preview.error.message}</span>
        ) : (
          <>
            {describe(form.schedule)}
            {preview.data && (
              <span className="text-muted"> · {preview.data.next.map(when).join(', ')}</span>
            )}
          </>
        )}
      </p>
      {job && job.runs.length > 0 && (
        <div>
          <div className="text-xs text-muted mb-1">{t.cron.runs}</div>
          {job.runs.slice(0, 5).map((r) => (
            <div
              key={r.id}
              className={`flex gap-4 py-1 font-mono text-xs ${fresh(r.id) ? 'animate-unfold' : ''}`}
            >
              <span className={`size-2.5 mt-1 rounded-sm ${r.ok ? 'bg-ok' : 'bg-bad'}`} />
              <span className="w-32">{ago(r.created_at)}</span>
              <span className={`w-10 ${r.ok ? '' : 'text-bad'}`}>{r.status ?? '—'}</span>
              <span className="text-muted">{took(r.ms)}</span>
              {r.trigger === 'manual' && <span className="text-muted">{t.cron.manual}</span>}
            </div>
          ))}
          {last?.body && (
            <pre
              key={last.id}
              className="mt-2 animate-unfold max-h-48 overflow-auto font-mono text-xs leading-5 p-4 rounded-xl bg-term text-term-text whitespace-pre-wrap break-all"
            >
              {last.body}
            </pre>
          )}
        </div>
      )}
      {error && <p className="text-bad text-xs font-mono whitespace-pre-wrap">{error.message}</p>}
      <div className="flex gap-2 justify-end items-center">
        {job ? (
          <>
            <Button
              ghost
              type="button"
              className={`me-auto transition-[color,box-shadow,transform] duration-150 ease-(--ease-out) ${sure ? 'text-bad ring-bad' : ''}`}
              disabled={remove.isPending}
              onClick={() => (sure ? remove.mutate() : setSure(true))}
            >
              {sure ? t.cron.sure : t.cron.remove}
            </Button>
            <Button
              ghost
              type="button"
              className="inline-flex items-center gap-2"
              disabled={run.isPending || busy}
              onClick={() => run.mutate()}
            >
              {busy && (
                <span className="relative flex size-2">
                  <span className="absolute inset-0 rounded-full bg-run opacity-60 animate-ping" />
                  <span className="size-2 rounded-full bg-run" />
                </span>
              )}
              {busy ? t.cron.running : t.cron.runNow}
            </Button>
            <Button type="submit" disabled={submit.isPending}>
              {t.kit.save}
            </Button>
          </>
        ) : (
          <>
            <Button ghost type="button" onClick={onDone}>
              {t.cron.cancel}
            </Button>
            <Button type="submit" disabled={submit.isPending}>
              {t.cron.create}
            </Button>
          </>
        )}
      </div>
    </form>
  )
}
