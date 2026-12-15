import { useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import { api, isActive, json } from '../api'
import { t } from '../i18n'
import { githubRepo } from '../ui/github'
import { Button, Input } from '../ui/kit'
import { useApp } from './AppPage'
import { Version } from '../ui/Version'

export function DeleteApp() {
  const { slug, app } = useApp()
  const queryClient = useQueryClient()
  const navigate = useNavigate()
  const [typed, setTyped] = useState('')
  const [volumes, setVolumes] = useState(false)
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const deploy = app?.deployments[0]
  const repo = app?.source.kind === 'deploy_key' && githubRepo(app.repo_url)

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
        <span className="inline-block rtl:-scale-x-100">←</span> {slug}
      </Link>
      <h1 className="font-display tracking-tight text-3xl font-bold mt-3 mb-6">
        {t.remove.title(slug)}
      </h1>
      {!app ? null : deploy && isActive(deploy.status) ? (
        <section className="rounded-2xl bg-white ring-2 ring-run px-6 py-5 flex items-center gap-4">
          <span className="flex-1">{t.remove.deploying}</span>
          <Link to="/apps/$slug" params={{ slug }} className="text-xs underline">
            {t.remove.seeLog}
          </Link>
        </section>
      ) : (
        <>
          <section className="rounded-2xl bg-white ring-1 ring-line px-6 py-5">
            <ul className="divide-y divide-line">
              <li className="py-2">
                {t.remove.stopsContainers} <span className="font-mono text-xs">{slug}</span>
              </li>
              {app.domain && (
                <li className="py-2">
                  {t.remove.removesDomain[0]}{' '}
                  <span className="font-mono text-xs">{app.domain}</span>{' '}
                  {t.remove.removesDomain[1]}
                </li>
              )}
              <li className="py-2">{t.remove.deletesData}</li>
              {repo && (
                <li className="py-2 flex gap-3">
                  {t.remove.githubLeftovers}
                  <a
                    href={`${repo}/settings/hooks`}
                    target="_blank"
                    rel="noreferrer"
                    className="ms-auto text-xs underline"
                  >
                    {t.remove.open}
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
                {t.remove.volumes}
                <br />
                <span className="text-xs text-muted">{t.remove.volumesHint}</span>
              </span>
            </label>
            <label className="block mt-5 text-xs text-muted">
              {t.remove.typeToConfirm[0]} <span className="font-mono text-ink">{slug}</span>{' '}
              {t.remove.typeToConfirm[1]}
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
              {busy ? t.remove.deleting : t.app.deleteApp}
            </Button>
          </div>
        </>
      )}
      <Version className="mt-10 block ms-auto" />
    </div>
  )
}
