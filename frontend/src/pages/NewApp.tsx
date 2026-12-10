import { useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { api, json, type App } from '../api'
import { CloneTest, Field, githubRepo, Step, useKey } from '../ui/github'
import { Button, Input } from '../ui/kit'

export function NewApp() {
  const queryClient = useQueryClient()
  const [created, setCreated] = useState<App>()
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  async function submit(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault()
    setBusy(true)
    setError('')
    try {
      const form = Object.fromEntries(new FormData(e.currentTarget))
      const app: App = await api('/api/apps', { method: 'POST', ...json(form) }).then((r) =>
        r.json(),
      )
      setCreated(app)
      void queryClient.invalidateQueries({ queryKey: ['apps'] })
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  const label = 'block text-xs text-muted'
  return (
    <div className="max-w-xl mx-auto py-10 px-6">
      <Link to="/" className="text-xs text-muted hover:text-ink">
        ← apps
      </Link>
      {!created ? (
        <>
          <h1 className="font-serif text-3xl font-semibold mt-3 mb-6">Novo app</h1>
          <form onSubmit={submit} className="space-y-4">
            <label className={label}>
              nome
              <Input
                name="slug"
                className="mt-1 text-sm text-ink"
                placeholder="robotnews-api"
                pattern="[a-z0-9][a-z0-9-]*"
                required
                autoFocus
              />
            </label>
            <label className={label}>
              repositório
              <Input
                name="repo_url"
                className="mt-1 font-mono text-ink"
                placeholder="git@github.com:usuario/repo.git"
                required
              />
            </label>
            <label className={label}>
              branch
              <Input
                name="branch"
                className="mt-1 font-mono text-ink"
                defaultValue="main"
                required
              />
            </label>
            {error && <p className="text-bad text-xs">{error}</p>}
            <Button disabled={busy}>Criar</Button>
          </form>
        </>
      ) : (
        <Connect app={created} />
      )}
    </div>
  )
}

/** Everything GitHub needs, in the order its settings pages ask for it. */
function Connect({ app }: { app: App }) {
  const { data: key } = useKey(app.slug)
  const repo = githubRepo(app.repo_url)
  return (
    <>
      <h1 className="font-serif text-3xl font-semibold mt-3">Conecte ao GitHub</h1>
      <p className="mt-1 text-muted">
        {repo ? (
          <a
            href={`${repo}/settings`}
            target="_blank"
            rel="noreferrer"
            className="underline underline-offset-4 hover:text-ink"
          >
            {repo.replace('https://github.com/', '')} · Settings ↗
          </a>
        ) : (
          app.repo_url
        )}
      </p>
      <section className="mt-8 space-y-3">
        <Step n={1}>
          <h2 className="font-serif text-lg font-semibold">Deploy keys → Add deploy key</h2>
        </Step>
        {key?.public_key && (
          <Field label="Key · sem marcar Allow write access" value={key.public_key} dark />
        )}
        <CloneTest slug={app.slug} repo={repo} />
      </section>
      <section className="mt-8 space-y-3">
        <Step n={2}>
          <h2 className="font-serif text-lg font-semibold">Webhooks → Add webhook</h2>
        </Step>
        <Field label="Payload URL" value={app.webhook_url} />
        <Field label="Secret" value={app.webhook_secret ?? ''} />
        <p className="text-xs text-bad">O segredo não aparece de novo.</p>
        <p className="text-xs text-muted">Content type: application/json · Just the push event</p>
      </section>
      <div className="mt-10 flex justify-end">
        <Link to="/apps/$slug/github" params={{ slug: app.slug }}>
          <Button>Ir para o app</Button>
        </Link>
      </div>
    </>
  )
}
