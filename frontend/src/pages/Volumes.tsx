import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { api } from '../api'
import type { Volume } from '../bindings/Volume'
import { t } from '../i18n'
import { Skeleton } from '../ui/kit'
import { useService } from './AppPage'

const fetchVolumes = (slug: string, size: boolean): Promise<Volume[]> =>
  api(`/api/apps/${slug}/volumes${size ? '?size=true' : ''}`).then((r) => r.json())

const icon = 'size-3.5 shrink-0 text-muted'
const Disk = () => (
  <svg className={icon} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4">
    <ellipse cx="8" cy="4" rx="5.5" ry="2" />
    <path d="M2.5 4v8c0 1.1 2.5 2 5.5 2s5.5-.9 5.5-2V4M2.5 8c0 1.1 2.5 2 5.5 2s5.5-.9 5.5-2" />
  </svg>
)
const Folder = () => (
  <svg className={icon} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4">
    <path d="M2 4.5h4l1.5 1.5H14v6.5H2z" />
  </svg>
)

/** Each volume and server folder of the app, with the services that mount it. */
export function Volumes() {
  const { slug, services } = useService()
  const { data: fast } = useQuery({
    queryKey: ['volumes', slug],
    queryFn: () => fetchVolumes(slug, false),
  })
  // Measuring walks every volume on the host: seconds, so it fills in after.
  const { data: sized } = useQuery({
    queryKey: ['volumes', slug, 'size'],
    queryFn: () => fetchVolumes(slug, true),
    staleTime: 60_000,
  })
  const volumes = sized ?? fast
  if (!volumes) return <Skeleton />
  if (!volumes.length) return <p className="text-muted">{t.app.noVolumes}</p>
  return (
    <ul className="rounded-xl bg-white ring-1 ring-line divide-y divide-line">
      {volumes.map((v) => (
        <li key={`${v.bind}${v.name}`} className="px-4 py-3.5">
          <div className="flex items-center gap-2">
            {v.bind ? <Folder /> : <Disk />}
            <span className="font-mono text-xs font-medium truncate">{v.name}</span>
            {v.size && <span className="ms-auto font-mono text-xs">{v.size}</span>}
          </div>
          <div className="mt-2 ps-5.5 flex flex-wrap items-center gap-x-4 gap-y-2 text-xs">
            {v.mounts.map((m) => {
              const s = services?.find((s) => s.name === m.service)
              const dot =
                s?.state === 'running' ? 'bg-ok' : s?.exit_code != null ? 'bg-bad' : 'bg-line'
              return (
                <span key={`${m.service}${m.path}`} className="inline-flex items-center gap-2">
                  <Link
                    to="/apps/$slug/logs"
                    params={{ slug }}
                    search={{ service: m.service }}
                    className="inline-flex items-center gap-1.5 h-6 px-2 rounded-lg bg-white ring-1 ring-line hover:ring-ink"
                  >
                    <span className={`size-2 rounded-full ${dot}`} />
                    {m.service}
                  </Link>
                  <span className="font-mono text-muted">
                    {m.path}
                    {m.read_only && ' ro'}
                  </span>
                </span>
              )
            })}
          </div>
        </li>
      ))}
    </ul>
  )
}
