import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, Outlet, useParams } from '@tanstack/react-router'
import { useState } from 'react'
import { ago, api, deploy, fetchApps, isActive } from '../api'
import { CloneTest, Field, githubRepo, Step, useKey, useRotate } from '../ui/github'
import { LiveLog } from '../ui/LiveLog'
import { Button, Dot, Input } from '../ui/kit'

export function useApp() {
  const { slug } = useParams({ strict: false }) as { slug: string }
  const { data } = useQuery({ queryKey: ['apps'], queryFn: fetchApps, refetchInterval: 5000 })
  return { slug, app: data?.find((a) => a.slug === slug) }
}

export function AppPage() {
  const { slug, app } = useApp()
  const queryClient = useQueryClient()
  const run = useMutation({
    mutationFn: () => deploy(slug),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['apps'] }),
  })
  const active = app?.deployments[0] && isActive(app.deployments[0].status)
  const tab = 'pb-3 -mb-px border-b-2 border-transparent hover:text-ink'
  const on = { className: 'text-ink font-medium !border-ink' }

  return (
    <div className="max-w-3xl mx-auto py-10 px-6">
      <Link to="/" className="text-xs text-muted hover:text-ink">
        ← apps
      </Link>
      <div className="mt-3 flex items-center gap-4">
        <h1 className="font-serif text-3xl font-semibold">{slug}</h1>
        <span className="text-xs text-muted">
          {[app?.domain, app?.branch].filter(Boolean).join(' · ')}
        </span>
        <Button
          className="ml-auto"
          disabled={!!active || run.isPending}
          onClick={() => run.mutate()}
        >
          Deploy
        </Button>
      </div>
      <nav className="mt-6 flex gap-5 text-muted border-b border-line">
        <Link
          to="/apps/$slug"
          params={{ slug }}
          activeOptions={{ exact: true }}
          className={tab}
          activeProps={on}
        >
          deploys
        </Link>
        <Link to="/apps/$slug/variaveis" params={{ slug }} className={tab} activeProps={on}>
          variáveis
        </Link>
        <Link to="/apps/$slug/dominio" params={{ slug }} className={tab} activeProps={on}>
          domínio
        </Link>
        <Link to="/apps/$slug/github" params={{ slug }} className={tab} activeProps={on}>
          github
        </Link>
      </nav>
      <div className="mt-6">
        <Outlet />
      </div>
    </div>
  )
}

export function Deploys() {
  const { app } = useApp()
  const [picked, setPicked] = useState<number>()
  if (!app) return null
  if (app.deployments.length === 0) return <p className="text-muted">Nenhum deploy ainda.</p>
  const shown = picked ?? app.deployments[0].id

  return (
    <div className="space-y-4">
      <LiveLog id={shown} className="max-h-[28rem] min-h-40" />
      <ul className="rounded-2xl bg-white/60 ring-1 ring-line divide-y divide-line">
        {app.deployments.map((d) => (
          <li key={d.id}>
            <button
              onClick={() => setPicked(d.id)}
              className={`w-full px-5 py-3 flex items-center gap-3 text-left cursor-pointer hover:bg-white ${d.id === shown ? 'bg-white' : ''}`}
            >
              <Dot status={d.status} />
              <span className="font-medium">#{d.id}</span>
              <span className="text-muted">{d.trigger}</span>
              <span className="font-mono text-xs text-muted">{d.commit?.slice(0, 7)}</span>
              <span className="ml-auto text-xs text-muted">{ago(d.created_at)}</span>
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
  const { data } = useQuery({
    queryKey: ['env', slug],
    queryFn: () => api(`/api/apps/${slug}/env`).then((r) => r.text()),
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

  return (
    <div>
      <textarea
        value={value}
        onChange={(e) => setDraft(e.target.value)}
        spellCheck={false}
        rows={14}
        placeholder="NOME=valor"
        className="w-full font-mono text-xs leading-7 p-4 rounded-xl bg-term text-term-text outline-none"
      />
      {save.error && <p className="text-bad text-xs mt-2">{String(save.error.message)}</p>}
      <div className="mt-4 flex gap-2 justify-end items-center">
        {save.isSuccess && draft === undefined && (
          <span className="text-xs text-ok mr-2">salvo</span>
        )}
        <Button ghost disabled={save.isPending} onClick={() => save.mutate(false)}>
          Salvar
        </Button>
        <Button disabled={save.isPending} onClick={() => save.mutate(true)}>
          Salvar e fazer deploy
        </Button>
      </div>
    </div>
  )
}

type DomainBody = { domain: string | null; port: number | null; https: boolean }

export function Domain() {
  const { slug, app } = useApp()
  const queryClient = useQueryClient()
  const [draft, setDraft] = useState<{ domain: string; port: string; https: boolean }>()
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
  if (!app) return null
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
        save.mutate({ domain, port: Number(form.port) || null, https: form.https })
      }}
    >
      <div className="grid grid-cols-[1fr_8rem] gap-3">
        <label className="block text-xs text-muted">
          domínio
          <Input
            className="mt-1 font-mono text-xs text-ink"
            placeholder="app.exemplo.com"
            value={form.domain}
            onChange={(e) => edit({ domain: e.target.value })}
          />
        </label>
        <label className="block text-xs text-muted">
          porta local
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
        <span className="w-9 h-5 rounded-full bg-line peer-checked:bg-ok peer-focus-visible:ring-2 ring-ink relative after:absolute after:top-0.5 after:left-0.5 peer-checked:after:left-4.5 after:size-4 after:rounded-full after:bg-white after:transition-all" />
        HTTPS automático
      </label>
      {domain && form.port && (
        <pre className="mt-6 font-mono text-xs leading-6 p-4 rounded-xl bg-term text-term-text">
          {`${form.https ? '' : 'http://'}${domain} {\n  reverse_proxy 127.0.0.1:${form.port}\n}`}
        </pre>
      )}
      {save.error && (
        <p className="mt-3 text-bad text-xs font-mono whitespace-pre-wrap">{save.error.message}</p>
      )}
      <div className="mt-6 flex gap-2 justify-end items-center">
        {save.isSuccess && !draft && <span className="text-xs text-ok mr-2">salvo</span>}
        {app.domain && (
          <Button
            ghost
            type="button"
            disabled={save.isPending}
            onClick={() => save.mutate({ domain: null, port: null, https: form.https })}
          >
            Remover domínio
          </Button>
        )}
        <Button type="submit" disabled={save.isPending || !domain}>
          Salvar
        </Button>
      </div>
    </form>
  )
}

export function GitHub() {
  const { slug, app } = useApp()
  const { data: key } = useKey(slug)
  const newKey = useRotate(`/api/apps/${slug}/key`, ['key', slug])
  const newSecret = useRotate<{ webhook_secret: string }>(`/api/apps/${slug}/secret`, ['apps'])
  if (!app) return null
  const push = app.deployments.find((d) => d.trigger === 'push')
  const repo = githubRepo(app.repo_url)
  const confirmed = (msg: string) => window.confirm(msg)

  return (
    <ul className="rounded-2xl bg-white ring-1 ring-line divide-y divide-line">
      <li className="p-5 space-y-3">
        <Step n={1}>
          <b className="font-medium">Deploy key</b>
          {repo && (
            <a
              href={`${repo}/settings/keys`}
              target="_blank"
              rel="noreferrer"
              className="text-xs text-muted underline underline-offset-4 hover:text-ink"
            >
              abrir no GitHub ↗
            </a>
          )}
        </Step>
        {key?.public_key ? (
          <Field label="Chave pública" value={key.public_key} dark />
        ) : (
          <p className="text-xs text-muted">Sem chave. Repositórios públicos não precisam.</p>
        )}
        <div className="flex items-center gap-4">
          <CloneTest slug={slug} repo={repo} ghost />
          <button
            type="button"
            disabled={newKey.isPending}
            onClick={() =>
              (!key?.public_key || confirmed('A chave atual para de funcionar. Trocar?')) &&
              newKey.mutate()
            }
            className="ml-auto shrink-0 text-xs text-muted underline underline-offset-4 cursor-pointer hover:text-ink"
          >
            {key?.public_key ? 'Trocar chave' : 'Gerar chave'}
          </button>
        </div>
      </li>
      <li className="p-5 space-y-3">
        <Step n={2}>
          <b className="font-medium">Webhook</b>
          <span className={`text-xs ${push ? 'text-ok' : 'text-run'}`}>
            {push ? `último push ${ago(push.created_at)}` : 'nenhum push recebido ainda'}
          </span>
        </Step>
        <Field label="Payload URL" value={app.webhook_url} />
        {newSecret.data ? (
          <>
            <Field label="Novo secret" value={newSecret.data.webhook_secret} />
            <p className="text-xs text-bad">Cole no GitHub agora. Não aparece de novo.</p>
          </>
        ) : (
          <button
            type="button"
            disabled={newSecret.isPending}
            onClick={() =>
              confirmed('Pushes com o segredo atual passam a ser recusados. Gerar novo?') &&
              newSecret.mutate()
            }
            className="text-xs text-muted underline underline-offset-4 cursor-pointer hover:text-ink"
          >
            Gerar novo segredo
          </button>
        )}
      </li>
    </ul>
  )
}
