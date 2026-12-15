import { useQuery, useQueryClient } from '@tanstack/react-query'
import { Link, Navigate, useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import {
  ago,
  api,
  connectGitHub,
  fetchApps,
  fetchGitHub,
  fetchGitLab,
  json,
  type App,
  type Repo,
} from '../api'
import hi from '../assets/tatu-hi.webp'
import { t } from '../i18n'
import { DeployKeyForm, WebhookForm } from '../ui/github'
import { GitLabConnect } from '../ui/gitlab'
import { Button, Input, Skeleton } from '../ui/kit'
import { DbLogo, NewDatabase } from '../ui/database'
import { GitHubLogo, GitLabLogo } from './Server'
import { Version } from '../ui/Version'

const label = 'block text-xs text-muted'

type Forge = 'github' | 'gitlab'

const gitParam = () => new URLSearchParams(window.location.search).get('git')

/** The home with no apps: pick where the code lives, then the repo, right there. */
export function FirstApp() {
  const gh = useQuery({ queryKey: ['github'], queryFn: fetchGitHub })
  const gl = useQuery({ queryKey: ['gitlab'], queryFn: fetchGitLab })
  const [pick, setPick] = useState<Forge | 'url' | 'db' | undefined>(() =>
    gitParam() === 'gitlab' ? 'gitlab' : undefined,
  )
  if (!gh.data || !gl.data) return <Skeleton rows={2} />
  const choice = pick ?? (gh.data.connected ? 'github' : gl.data.connected ? 'gitlab' : undefined)
  const change = (
    <button
      type="button"
      onClick={() => setPick(undefined)}
      className="mt-6 text-xs text-muted underline underline-offset-4 cursor-pointer hover:text-ink"
    >
      {t.newApp.change}
    </button>
  )
  if (choice === 'url') return <Manual>{change}</Manual>
  if (choice === 'db')
    return (
      <div className="max-w-md mx-auto">
        <NewDatabase />
        <div className="text-center">{change}</div>
      </div>
    )
  const tile = (onClick: () => void, logo: React.ReactNode, name: string, delay: number) => (
    <button
      type="button"
      onClick={onClick}
      style={{ animationDelay: `${delay}ms` }}
      className="flex flex-col items-center gap-3 p-6 rounded-2xl bg-white ring-1 ring-line cursor-pointer hover:ring-2 hover:ring-ink animate-rise transition-transform duration-150 ease-(--ease-out) active:scale-97"
    >
      {logo}
      <span className="font-medium">{name}</span>
    </button>
  )
  return (
    <>
      <h2 className="text-center font-display tracking-tight text-3xl font-bold">
        {t.newApp.first}
      </h2>
      <div className={`relative mx-auto ${choice ? 'max-w-2xl pt-40' : 'max-w-xl pt-64'}`}>
        <img
          src={hi}
          alt=""
          className={`absolute -top-2 inset-x-0 mx-auto pointer-events-none origin-[50%_90%] animate-hello ${choice ? 'w-52' : 'w-80'}`}
        />
        <div className="relative">
          {!choice ? (
            <div className="grid grid-cols-4 gap-3">
              {tile(
                () => (gh.data.connected ? setPick('github') : void connectGitHub()),
                <GitHubLogo />,
                'GitHub',
                260,
              )}
              {tile(() => setPick('gitlab'), <GitLabLogo />, 'GitLab', 310)}
              {tile(
                () => setPick('url'),
                <span className="font-mono text-muted leading-6">git</span>,
                t.newApp.repoUrl,
                375,
              )}
              {tile(
                () => setPick('db'),
                <span className="flex gap-1">
                  <DbLogo id="postgres" />
                  <DbLogo id="redis" />
                  <DbLogo id="mysql" />
                </span>,
                t.db.newDb.replace(/^\+ /, ''),
                440,
              )}
            </div>
          ) : (choice === 'github' ? gh : gl).data?.connected ? (
            <div className="rounded-2xl bg-white ring-1 ring-line p-5">
              <Picker key={choice} forge={choice} />
            </div>
          ) : (
            <GitLabConnect />
          )}
        </div>
        {choice && <div className="text-center">{change}</div>}
      </div>
    </>
  )
}

export function NewApp() {
  const [forge, setForge] = useState<Forge>(() => (gitParam() === 'gitlab' ? 'gitlab' : 'github'))
  const gh = useQuery({ queryKey: ['github'], queryFn: fetchGitHub })
  const gl = useQuery({ queryKey: ['gitlab'], queryFn: fetchGitLab })
  const apps = useQuery({ queryKey: ['apps'], queryFn: fetchApps })
  const [manual, setManual] = useState(false)
  const other = (
    <button
      type="button"
      onClick={() => setManual(!manual)}
      className="mt-6 text-xs text-muted underline underline-offset-4 cursor-pointer hover:text-ink"
    >
      {manual ? t.newApp.pickFromGitHub : t.newApp.otherGit}
    </button>
  )
  const connected = forge === 'github' ? gh.data?.connected : gl.data?.connected
  const tab = (f: Forge, name: string) => (
    <button
      type="button"
      onClick={() => setForge(f)}
      className={`pb-3 -mb-px border-b-2 cursor-pointer hover:text-ink ${forge === f ? 'text-ink font-medium border-ink' : 'border-transparent'}`}
    >
      {name}
    </button>
  )
  // GitHub and GitLab send the browser back here; with no apps yet, the home is where that flow lives.
  if (apps.data?.length === 0) return <Navigate to="/" search={{ git: gitParam() ?? undefined }} />
  return (
    <div className="max-w-2xl mx-auto py-10 px-6">
      <Link to="/" className="text-xs text-muted hover:text-ink">
        {t.nav.back}
      </Link>
      {manual ? (
        <Manual>{other}</Manual>
      ) : (
        <>
          <h1 className="font-display tracking-tight text-3xl font-bold mt-3 mb-6">
            {t.newApp.title}
          </h1>
          <nav className="mb-6 flex gap-5 text-muted border-b border-line">
            {tab('github', 'GitHub')}
            {tab('gitlab', 'GitLab')}
          </nav>
          {connected === undefined ? null : connected ? (
            <Picker key={forge} forge={forge} />
          ) : forge === 'gitlab' ? (
            <GitLabConnect />
          ) : (
            <div className="rounded-2xl bg-white ring-1 ring-line px-6 py-8 text-center">
              <p className="mb-5">{t.newApp.connectPrompt}</p>
              <Button onClick={() => void connectGitHub()}>{t.newApp.connect}</Button>
            </div>
          )}
          {other}
        </>
      )}
      <Version className="mt-10 block ms-auto" />
    </div>
  )
}

/** Repo list from the connected forge; creating deploys right away. */
function Picker({ forge }: { forge: Forge }) {
  const queryClient = useQueryClient()
  const navigate = useNavigate()
  const repos = useQuery({
    queryKey: [forge, 'repos'],
    queryFn: (): Promise<Repo[]> => api(`/api/${forge}/repos`).then((r) => r.json()),
  })
  const [q, setQ] = useState('')
  const [repo, setRepo] = useState<Repo>()
  const [slug, setSlug] = useState('')
  const [branch, setBranch] = useState('')
  const branches = useQuery({
    queryKey: [forge, 'branches', repo?.full_name],
    enabled: !!repo,
    queryFn: (): Promise<string[]> =>
      api(`/api/${forge}/branches?repo=${encodeURIComponent(repo!.full_name)}`).then((r) =>
        r.json(),
      ),
  })
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  function pick(r: Repo) {
    setRepo(r)
    setSlug(
      r.full_name
        .split('/')
        .pop()!
        .toLowerCase()
        .replace(/[^a-z0-9-]+/g, '-')
        .replace(/^-+/, ''),
    )
    setBranch(r.default_branch)
  }

  async function submit(e: React.FormEvent) {
    e.preventDefault()
    setBusy(true)
    setError('')
    try {
      await api('/api/apps', {
        method: 'POST',
        ...json({ slug, branch, source: { kind: forge, repo: repo!.full_name } }),
      })
      await queryClient.invalidateQueries({ queryKey: ['apps'] })
      void navigate({ to: '/apps/$slug', params: { slug } })
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
      setBusy(false)
    }
  }

  const shown = repos.data?.filter((r) => r.full_name.toLowerCase().includes(q.toLowerCase()))
  return (
    <>
      {!repo ? (
        <>
          <Input
            placeholder={t.newApp.search}
            value={q}
            onChange={(e) => setQ(e.target.value)}
            autoFocus
          />
          {repos.error && <p className="mt-4 text-bad text-xs">{repos.error.message}</p>}
          <ul className="mt-3 rounded-2xl bg-white ring-1 ring-line divide-y divide-line">
            {shown?.map((r) => (
              <li key={r.full_name}>
                <button
                  type="button"
                  onClick={() => pick(r)}
                  className="w-full px-5 py-3 flex items-center gap-3 text-start cursor-pointer hover:bg-sand"
                >
                  <span className="font-mono text-sm">{r.full_name}</span>
                  {r.private && <span className="text-xs text-muted">{t.newApp.private}</span>}
                  {r.pushed_at && (
                    <span className="ms-auto text-xs text-muted">{ago(r.pushed_at)}</span>
                  )}
                </button>
              </li>
            ))}
            {shown?.length === 0 && (
              <li className="px-5 py-3 text-xs text-muted">{t.newApp.noRepos}</li>
            )}
          </ul>
        </>
      ) : (
        <form onSubmit={submit} className="space-y-4">
          <div className="flex items-center gap-3 rounded-xl bg-white ring-1 ring-line px-4 py-3">
            <span className="font-mono text-sm">{repo.full_name}</span>
            <button
              type="button"
              onClick={() => setRepo(undefined)}
              className="ms-auto text-xs text-muted underline underline-offset-4 cursor-pointer hover:text-ink"
            >
              {t.newApp.change}
            </button>
          </div>
          <label className={label}>
            {t.newApp.name}
            <Input
              value={slug}
              onChange={(e) => setSlug(e.target.value)}
              className="mt-1 text-sm text-ink"
              pattern="[a-z0-9][a-z0-9-]*"
              required
            />
          </label>
          <label className={label}>
            branch
            <select
              value={branch}
              onChange={(e) => setBranch(e.target.value)}
              className="mt-1 w-full rounded-xl bg-white ring-1 ring-line px-4 py-3 font-mono text-ink outline-none focus:ring-ink"
            >
              {(branches.data ?? [branch]).map((b) => (
                <option key={b}>{b}</option>
              ))}
            </select>
          </label>
          {error && <p className="text-bad text-xs">{error}</p>}
          <Button disabled={busy}>{t.newApp.createAndDeploy}</Button>
        </form>
      )}
    </>
  )
}

/** Any git remote: URL, then a deploy key and webhook to paste on GitHub. */
function Manual({ children }: { children: React.ReactNode }) {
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

  if (created) return <Connect app={created} />
  return (
    <>
      <h1 className="font-display tracking-tight text-3xl font-bold mt-3 mb-6">{t.newApp.title}</h1>
      <form onSubmit={submit} className="space-y-4">
        <label className={label}>
          {t.newApp.name}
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
          {t.newApp.repository}
          <Input
            name="repo_url"
            className="mt-1 font-mono text-ink"
            placeholder={t.newApp.repoPlaceholder}
            required
          />
        </label>
        <label className={label}>
          branch
          <Input name="branch" className="mt-1 font-mono text-ink" defaultValue="main" required />
        </label>
        {error && <p className="text-bad text-xs">{error}</p>}
        <Button disabled={busy}>{t.newApp.create}</Button>
      </form>
      {children}
    </>
  )
}

/** Everything GitHub needs, in the order its settings pages ask for it. */
function Connect({ app }: { app: App }) {
  return (
    <>
      <h1 className="font-display tracking-tight text-3xl font-bold mt-3 mb-6">
        {t.newApp.connectTitle}
      </h1>
      <div className="space-y-4">
        <DeployKeyForm app={app} />
        <WebhookForm app={app} secret={app.webhook_secret} />
      </div>
      <div className="mt-10 flex justify-end">
        <Link to="/apps/$slug" params={{ slug: app.slug }}>
          <Button>{t.newApp.goToApp}</Button>
        </Link>
      </div>
    </>
  )
}
