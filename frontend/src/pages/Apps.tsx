import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, useNavigate } from '@tanstack/react-router'
import { ago, api, deploy, fetchApps, isActive, type App } from '../api'
import { LiveLog } from '../ui/LiveLog'
import { Button, Dot, Square } from '../ui/kit'

export function Apps() {
  const navigate = useNavigate()
  const { data: apps } = useQuery({ queryKey: ['apps'], queryFn: fetchApps, refetchInterval: 5000 })

  async function signOut() {
    await api('/api/session', { method: 'DELETE' })
    void navigate({ to: '/login' })
  }

  return (
    <div className="max-w-3xl mx-auto py-10 px-6">
      <header className="flex items-baseline mb-8">
        <h1 className="font-serif text-3xl font-semibold">tatu</h1>
        <button
          onClick={signOut}
          className="ml-auto text-muted text-xs cursor-pointer hover:text-ink"
        >
          sair
        </button>
      </header>
      <div className="space-y-3">
        {apps?.map((app) => (
          <AppCard key={app.slug} app={app} />
        ))}
        <Link
          to="/novo"
          className="block text-center rounded-2xl border border-dashed border-[#d8cdbb] p-4 text-muted hover:text-ink"
        >
          + novo app
        </Link>
      </div>
    </div>
  )
}

function AppCard({ app }: { app: App }) {
  const queryClient = useQueryClient()
  const last = app.deployments[0]
  const active = last && isActive(last.status)
  const run = useMutation({
    mutationFn: () => deploy(app.slug),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['apps'] }),
  })

  const where = [app.domain, app.branch].filter(Boolean).join(' · ')
  const state = !last
    ? 'nunca publicado'
    : active
      ? 'fazendo deploy'
      : last.status === 'failed'
        ? `último deploy falhou ${ago(last.finished_at ?? last.created_at)}`
        : `no ar ${ago(last.finished_at ?? last.created_at)}`

  return (
    <section
      className={`rounded-2xl ring-1 ring-line ${active ? 'bg-white shadow-sm' : 'bg-white/60'}`}
    >
      <div className="p-5 flex items-center gap-3">
        <Dot status={last?.status} />
        <Link to="/apps/$slug" params={{ slug: app.slug }} className="min-w-0 group">
          <div className="font-medium text-base group-hover:underline underline-offset-4">
            {app.slug}
          </div>
          <div
            className={`text-xs truncate ${last?.status === 'failed' ? 'text-bad' : 'text-muted'}`}
          >
            {where} · {state}
          </div>
        </Link>
        <Button
          ghost={!active}
          className="ml-auto"
          disabled={active || run.isPending}
          onClick={() => run.mutate()}
        >
          Deploy
        </Button>
      </div>
      {active && <LiveLog id={last.id} className="mx-5 mb-4 max-h-64" />}
      {app.deployments.length > 0 && (
        <div className="px-5 pb-4 flex gap-1.5 items-center text-xs text-muted">
          {app.deployments.slice(0, 10).map((d) => (
            <Square key={d.id} status={d.status} />
          ))}
        </div>
      )}
    </section>
  )
}
