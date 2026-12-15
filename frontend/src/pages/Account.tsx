import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { api } from '../api'
import { t } from '../i18n'
import { Copy } from '../ui/kit'
import { Version } from '../ui/Version'

type Session = { email: string; api_key: string }

/** Claude Code's `.mcp.json`; other clients take the same url and header. */
const config = (key: string) =>
  JSON.stringify(
    {
      mcpServers: {
        tatu: {
          type: 'http',
          url: `${location.origin}/mcp`,
          headers: { Authorization: `Bearer ${key}` },
        },
      },
    },
    null,
    2,
  )

export function Account() {
  const queryClient = useQueryClient()
  const { data } = useQuery({
    queryKey: ['session'],
    queryFn: (): Promise<Session> => api('/api/session').then((r) => r.json()),
  })
  const rotate = useMutation({
    mutationFn: (): Promise<Session> =>
      api('/api/session/key', { method: 'POST' }).then((r) => r.json()),
    onSuccess: (s) => queryClient.setQueryData(['session'], s),
  })
  const masked = data && `${data.api_key.slice(0, 3)}…${data.api_key.slice(-4)}`
  return (
    <div className="max-w-3xl mx-auto py-10 px-6">
      <Link to="/" className="text-xs text-muted hover:text-ink">
        {t.nav.back}
      </Link>
      <h1 className="font-display tracking-tight text-3xl font-bold mt-3">{t.account.title}</h1>
      <p className="mt-2 text-xs text-muted">{data?.email}</p>
      {data && masked && (
        <section className="mt-8 rounded-2xl bg-white ring-1 ring-line p-6">
          <h2 className="font-medium">MCP</h2>
          <div className="mt-4 flex gap-2 items-center">
            <span className="flex-1 rounded-lg px-3 py-2 font-mono text-xs bg-sand ring-1 ring-line">
              {masked}
            </span>
            <Copy text={data.api_key} />
            <button
              type="button"
              onClick={() => rotate.mutate()}
              disabled={rotate.isPending}
              className="shrink-0 px-3.5 py-1.5 rounded-full ring-1 ring-edge text-xs text-bad cursor-pointer hover:bg-white"
            >
              {t.account.rotate}
            </button>
          </div>
          <div className="relative mt-3">
            <pre className="rounded-xl bg-[#1f1b16] text-[#d9cfbf] font-mono text-xs p-4 overflow-x-auto">
              {config(masked)}
            </pre>
            <div className="absolute top-2 inset-e-2 bg-sand rounded-full">
              <Copy text={config(data.api_key)} />
            </div>
          </div>
        </section>
      )}
      <Version className="mt-10 block ms-auto" />
    </div>
  )
}
