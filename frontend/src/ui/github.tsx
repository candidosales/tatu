import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { api, type CloneCheck, type Key } from '../api'
import { Button, Copy } from './kit'

/** `https://github.com/owner/repo` for a GitHub remote, else null. */
export function githubRepo(url: string): string | null {
  const m = url.match(/github\.com[:/]([^/]+\/[^/]+?)(\.git)?$/)
  return m ? `https://github.com/${m[1]}` : null
}

export const Step = ({ n, children }: { n: number; children: React.ReactNode }) => (
  <div className="flex items-center gap-3">
    <span className="size-6 shrink-0 rounded-full bg-ink text-sand grid place-items-center text-xs">
      {n}
    </span>
    {children}
  </div>
)

export const Field = ({ label, value, dark }: { label: string; value: string; dark?: boolean }) => (
  <div>
    <div className="flex items-end gap-3 text-xs text-muted">
      {label}
      <span className="ml-auto">
        <Copy text={value} />
      </span>
    </div>
    <div
      className={`mt-2 rounded-xl p-3 font-mono text-xs break-all ${dark ? 'bg-term text-term-text' : 'bg-white ring-1 ring-line'}`}
    >
      {value}
    </div>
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
}: {
  slug: string
  repo: string | null
  ghost?: boolean
}) {
  const test = useMutation({
    mutationFn: (): Promise<CloneCheck> =>
      api(`/api/apps/${slug}/check`, { method: 'POST' }).then((r) => r.json()),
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
        {test.isPending ? 'Testando…' : 'Testar clone'}
      </Button>
      {r && (
        <span
          className={`text-xs font-mono truncate ${r.ok ? 'text-ok' : 'text-bad'}`}
          title={r.message}
        >
          {r.ok ? `✓ ${r.message.slice(0, 7)}` : r.message}
        </span>
      )}
      {r && !r.ok && repo && (
        <a
          className="shrink-0 text-xs underline text-bad"
          href={`https://github.com/${repo}/settings/keys/new`}
          target="_blank"
          rel="noreferrer"
        >
          Adicionar no GitHub ↗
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
