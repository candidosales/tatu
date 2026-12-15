import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { ago, api, type App, type CloneCheck, type Key } from '../api'
import { t, tr } from '../i18n'
import { ask, Button, Copy, Eye, MASK } from './kit'

/** `https://github.com/owner/repo` for a GitHub remote, else null. */
export function githubRepo(url: string): string | null {
  const m = url.match(/github\.com[:/]([^/]+\/[^/]+?)(\.git)?$/)
  return m ? `https://github.com/${m[1]}` : null
}

/** Numbered step; green ✓ once done, amber ring while waiting. */
const Step = ({ done, n, children }: { done: boolean; n?: number; children: React.ReactNode }) => (
  <div className="flex items-center gap-3">
    {done ? (
      <span className="size-6 shrink-0 rounded-full bg-ok text-white grid place-items-center text-xs">
        ✓
      </span>
    ) : (
      <span className="size-6 shrink-0 rounded-full ring-2 ring-run text-run grid place-items-center text-xs font-medium">
        {n}
      </span>
    )}
    {children}
  </div>
)

export function useKey(slug: string) {
  return useQuery({
    queryKey: ['key', slug],
    queryFn: (): Promise<Key> => api(`/api/apps/${slug}/key`).then((r) => r.json()),
  })
}

/** "Testar clone": asks the remote for the branch with the app's key. */
export function CloneTest({
  slug,
  repo,
  ghost,
  onOk,
}: {
  slug: string
  repo: string | null
  ghost?: boolean
  onOk?: () => void
}) {
  const test = useMutation({
    mutationFn: (): Promise<CloneCheck> =>
      api(`/api/apps/${slug}/check`, { method: 'POST' }).then((r) => r.json()),
    onSuccess: (r) => r.ok && onOk?.(),
  })
  const r = test.data
  return (
    <div className="flex items-center gap-3 min-w-0">
      <Button
        ghost={ghost}
        type="button"
        className="shrink-0 whitespace-nowrap"
        disabled={test.isPending}
        onClick={() => test.mutate()}
      >
        {test.isPending ? t.github.testing : t.github.testClone}
      </Button>
      {r && (
        <span
          className={`text-xs font-mono truncate ${r.ok ? 'text-ok' : 'text-bad'}`}
          title={r.message}
        >
          {r.ok ? `✓ ${r.message.slice(0, 7)}` : tr(r.message)}
        </span>
      )}
      {r && !r.ok && repo && (
        <a
          className="shrink-0 text-xs underline text-bad"
          href={`${repo}/settings/keys/new`}
          target="_blank"
          rel="noreferrer"
        >
          {t.github.addOnGitHub}
        </a>
      )}
    </div>
  )
}

export function useRotate<T>(path: string, invalidate: string[]) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (): Promise<T> => api(path, { method: 'POST' }).then((r) => r.json()),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: invalidate }),
  })
}

/** One field of a GitHub form, under the label GitHub prints next to it. */
export const Row = ({ label, children }: { label: string; children: React.ReactNode }) => (
  <div className="grid gap-1.5 sm:grid-cols-[8.5rem_1fr] sm:gap-4 items-center py-3">
    <span className="text-xs font-medium">{label}</span>
    <div className="flex items-center gap-2 min-w-0">{children}</div>
  </div>
)

export const Value = ({ children, dark }: { children: React.ReactNode; dark?: boolean }) => (
  <div
    className={`flex-1 min-w-0 rounded-lg px-3 py-2 font-mono text-xs break-all ${dark ? 'bg-term text-term-text max-h-20 overflow-auto' : 'bg-sand ring-1 ring-line'}`}
  >
    {children}
  </div>
)

export const Default = ({ children }: { children: React.ReactNode }) => (
  <span className="text-xs text-muted">{children}</span>
)

export const Card = ({
  done,
  step,
  title,
  href,
  aside,
  children,
}: {
  done: boolean
  step?: number
  title: string
  href: string | null
  aside?: React.ReactNode
  children: React.ReactNode
}) => (
  <section className="rounded-2xl bg-white ring-1 ring-line">
    <header className="px-5 py-4 border-b border-line">
      <Step done={done} n={step}>
        {href ? (
          <a
            href={href}
            target="_blank"
            rel="noreferrer"
            className="font-medium underline underline-offset-4 decoration-line hover:decoration-ink"
          >
            {title} ↗
          </a>
        ) : (
          <span className="font-medium">{title}</span>
        )}
        <span className="ms-auto">{aside}</span>
      </Step>
    </header>
    <div className="px-5 divide-y divide-line">{children}</div>
  </section>
)

/** GitHub's "Add deploy key" form, field by field. */
export function DeployKeyForm({ app }: { app: App }) {
  const { data: key } = useKey(app.slug)
  const newKey = useRotate(`/api/apps/${app.slug}/key`, ['key', app.slug])
  const repo = githubRepo(app.repo_url)
  const [tested, setTested] = useState(false)
  const cloned = tested || app.deployments.some((d) => d.status === 'success')
  if (key && !key.public_key)
    return (
      <Card done title="Deploy key" href={null}>
        <Row label={t.github.publicRepo}>
          <Default>{t.github.noKeyNeeded}</Default>
          <button
            type="button"
            onClick={() => newKey.mutate()}
            className="ms-auto text-xs text-muted underline underline-offset-4 cursor-pointer hover:text-ink"
          >
            {t.github.generateKey}
          </button>
        </Row>
      </Card>
    )
  return (
    <Card
      done={cloned}
      title="Deploy keys → Add deploy key"
      href={repo && `${repo}/settings/keys/new`}
      aside={
        <button
          type="button"
          disabled={newKey.isPending}
          onClick={async () =>
            (await ask({ ...t.github.confirmRotateKey, action: t.github.rotateKey })) &&
            newKey.mutate()
          }
          className="text-xs text-muted underline underline-offset-4 cursor-pointer hover:text-ink whitespace-nowrap"
        >
          {t.github.rotateKey}
        </button>
      }
    >
      <Row label="Title">
        <Value>tatu</Value>
        <Copy text="tatu" />
      </Row>
      <Row label="Key">
        <Value dark>{key?.public_key ?? '…'}</Value>
        {key?.public_key && <Copy text={key.public_key} />}
      </Row>
      <Row label="Allow write access">
        <Default>{t.github.leaveUnchecked}</Default>
      </Row>
      <div className="py-4">
        <CloneTest slug={app.slug} repo={repo} ghost onOk={() => setTested(true)} />
      </div>
    </Card>
  )
}

/** GitHub's "Add webhook" form, field by field. Only two fields need values. */
export function WebhookForm({ app, secret: given }: { app: App; secret?: string }) {
  const [secret, setSecret] = useState(given)
  const [shown, setShown] = useState(false)
  const rotate = useRotate<{ webhook_secret: string }>(`/api/apps/${app.slug}/secret`, ['apps'])
  const load = async (): Promise<string> => {
    if (secret) return secret
    const b: { webhook_secret: string } = await api(`/api/apps/${app.slug}/secret`).then((r) =>
      r.json(),
    )
    setSecret(b.webhook_secret)
    return b.webhook_secret
  }
  const push = app.deployments.find((d) => d.trigger === 'push')
  const repo = githubRepo(app.repo_url)

  return (
    <Card
      done={!!push}
      title="Webhooks → Add webhook"
      href={repo && `${repo}/settings/hooks/new`}
      aside={
        <span className={`text-xs ${push ? 'text-ok' : 'text-run'}`}>
          {push ? t.github.lastPushAgo(ago(push.created_at)) : t.github.waitingPush}
        </span>
      }
    >
      <Row label="Payload URL">
        <Value>{app.webhook_url}</Value>
        <Copy text={app.webhook_url} />
      </Row>
      <Row label="Content type">
        <Default>{t.github.anyType}</Default>
      </Row>
      <Row label="Secret">
        <Value>{shown && secret ? secret : MASK}</Value>
        <Eye open={shown} onClick={async () => (shown || (await load()), setShown((v) => !v))} />
        <Copy text={load} />
      </Row>
      <Row label="SSL, events, Active">
        <Default>{t.github.leaveDefault}</Default>
        <button
          type="button"
          disabled={rotate.isPending}
          onClick={async () =>
            (await ask({ ...t.github.confirmRotateSecret, action: t.github.rotateSecret })) &&
            rotate.mutate(undefined, {
              onSuccess: (b) => (setSecret(b.webhook_secret), setShown(true)),
            })
          }
          className="ms-auto text-xs text-muted underline underline-offset-4 cursor-pointer hover:text-ink"
        >
          {t.github.rotateSecret}
        </button>
      </Row>
    </Card>
  )
}
