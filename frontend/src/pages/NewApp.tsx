import { useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { useState } from 'react'
import { api, json, type App } from '../api'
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
      <h1 className="font-serif text-3xl font-semibold mt-3 mb-6">Novo app</h1>
      {!created ? (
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
            <Input name="branch" className="mt-1 font-mono text-ink" defaultValue="main" required />
          </label>
          {error && <p className="text-bad text-xs">{error}</p>}
          <Button disabled={busy}>Criar</Button>
        </form>
      ) : (
        <div className="rounded-2xl bg-white ring-1 ring-line p-6 space-y-3">
          <h2 className="font-serif text-xl font-semibold">Webhook</h2>
          <div className="font-mono text-xs">/hooks/{created.slug}</div>
          <div className="font-mono text-xs p-3 rounded-lg bg-[#fbf3e2] ring-1 ring-[#ecd9b0] break-all select-all">
            {created.webhook_secret}
          </div>
          <p className="text-xs text-bad">Copie agora. Este segredo não aparece de novo.</p>
          <div className="flex justify-end">
            <Link to="/apps/$slug" params={{ slug: created.slug }}>
              <Button>Concluir</Button>
            </Link>
          </div>
        </div>
      )}
    </div>
  )
}
