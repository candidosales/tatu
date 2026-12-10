import { useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { api, json, type App } from '../api'
import { DeployKeyForm, WebhookForm } from '../ui/github'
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
      const app: App = await api('/api/apps', {
        method: 'POST',
        ...json(form),
      }).then((r) => r.json())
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
    <div className="max-w-2xl mx-auto py-10 px-6">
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
  return (
    <>
      <h1 className="font-serif text-3xl font-semibold mt-3 mb-6">Conecte ao GitHub</h1>
      <div className="space-y-4">
        <DeployKeyForm app={app} />
        <WebhookForm app={app} secret={app.webhook_secret} />
      </div>
      <div className="mt-10 flex justify-end">
        <Link to="/apps/$slug" params={{ slug: app.slug }}>
          <Button>Ir para o app</Button>
        </Link>
      </div>
    </>
  )
}
