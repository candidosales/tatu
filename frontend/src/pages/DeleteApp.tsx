import { useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import { api, isActive, json } from '../api'
import { githubRepo } from '../ui/github'
import { Button, Input } from '../ui/kit'
import { useApp } from './AppPage'

export function DeleteApp() {
  const { slug, app } = useApp()
  const queryClient = useQueryClient()
  const navigate = useNavigate()
  const [typed, setTyped] = useState('')
  const [volumes, setVolumes] = useState(false)
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const deploy = app?.deployments[0]
  const repo = app && !app.github_repo && githubRepo(app.repo_url)

  async function remove() {
    setBusy(true)
    setError('')
    try {
      await api(`/api/apps/${slug}`, { method: 'DELETE', ...json({ volumes }) })
      await queryClient.invalidateQueries({ queryKey: ['apps'] })
      void navigate({ to: '/' })
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
      setBusy(false)
    }
  }

  return (
    <div className="max-w-3xl mx-auto py-10 px-6">
      <Link to="/apps/$slug" params={{ slug }} className="text-xs text-muted hover:text-ink">
        ← {slug}
      </Link>
      <h1 className="font-serif text-3xl font-semibold mt-3 mb-6">Apagar {slug}</h1>
      {!app ? null : deploy && isActive(deploy.status) ? (
        <section className="rounded-2xl bg-white ring-2 ring-run px-6 py-5 flex items-center gap-4">
          <span className="flex-1">Deploy em andamento. Espere terminar.</span>
          <Link to="/apps/$slug" params={{ slug }} className="text-xs underline">
            ver log
          </Link>
        </section>
      ) : (
        <>
          <section className="rounded-2xl bg-white ring-1 ring-line px-6 py-5">
            <ul className="divide-y divide-line">
              <li className="py-2">
                Para os containers <span className="font-mono text-xs">{slug}</span>
              </li>
              {app.domain && (
                <li className="py-2">
                  Tira <span className="font-mono text-xs">{app.domain}</span> do Caddy
                </li>
              )}
              <li className="py-2">Apaga código, variáveis, deploy key e histórico de deploys</li>
              {repo && (
                <li className="py-2 flex gap-3">
                  Webhook e deploy key no GitHub ficam: apague lá
                  <a
                    href={`${repo}/settings/hooks`}
                    target="_blank"
                    rel="noreferrer"
                    className="ml-auto text-xs underline"
                  >
                    abrir ↗
                  </a>
                </li>
              )}
            </ul>
            <label className="mt-3 flex items-start gap-3 rounded-xl ring-1 ring-line px-4 py-3 cursor-pointer">
              <input
                type="checkbox"
                checked={volumes}
                onChange={(e) => setVolumes(e.target.checked)}
                className="mt-1 accent-bad"
              />
              <span>
                Apagar também os volumes
                <br />
                <span className="text-xs text-muted">dados do banco somem para sempre</span>
              </span>
            </label>
            <label className="block mt-5 text-xs text-muted">
              digite <span className="font-mono text-ink">{slug}</span> para confirmar
              <Input
                value={typed}
                onChange={(e) => setTyped(e.target.value)}
                className="mt-1 font-mono text-ink"
                autoComplete="off"
              />
            </label>
          </section>
          {error && <p className="mt-4 text-bad text-xs">{error}</p>}
          <div className="mt-6 flex justify-end">
            <Button
              className="!bg-bad hover:!bg-bad/90"
              disabled={typed !== slug || busy}
              onClick={() => void remove()}
            >
              {busy ? 'Apagando…' : 'Apagar app'}
            </Button>
          </div>
        </>
      )}
    </div>
  )
}
