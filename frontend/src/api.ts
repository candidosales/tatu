import type { App } from './bindings/App'
import type { GitLab } from './bindings/GitLab'
import type { Status } from './bindings/Status'
import type { Version } from './bindings/Version'
import { t, tr } from './i18n'

export type { App }
export type { Check } from './bindings/Check'
export type { CloneCheck } from './bindings/CloneCheck'
export type { Deployment } from './bindings/Deployment'
export type { Key } from './bindings/Key'
export type { GitHub } from './bindings/GitHub'
export type { GitLab }
export type { Repo } from './bindings/Repo'
export type { Service } from './bindings/Service'

export class HttpError extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message)
  }
}

/** Same-origin fetch. A 401 outside the sign-in steps sends the browser to /login. */
export async function api(path: string, init: RequestInit = {}): Promise<Response> {
  const res = await fetch(path, { credentials: 'same-origin', ...init })
  if (res.status === 401 && !(init.method === 'POST' && path.startsWith('/api/session'))) {
    window.location.assign('/login')
  }
  if (!res.ok) {
    const text = await res.text()
    let message = text
    try {
      const body = JSON.parse(text)
      // Validation errors come as `{ errors: { field: [...] } }`; the field names a message.
      message = body.errors
        ? Object.keys(body.errors).map(tr).join('\n')
        : tr(body.description ?? body.error ?? text)
    } catch {
      // plain-text body
    }
    throw new HttpError(res.status, message || `HTTP ${res.status}`)
  }
  return res
}

export const json = (body: unknown): RequestInit => ({
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify(body),
})

export const fetchApps = (): Promise<App[]> => api('/api/apps').then((r) => r.json())

export const fetchServices = (slug: string): Promise<import('./bindings/Service').Service[]> =>
  api(`/api/apps/${slug}/services`).then((r) => r.json())

export const fetchEnv = (slug: string): Promise<string> =>
  api(`/api/apps/${slug}/env`).then((r) => r.text())

export const fetchCron = (slug: string): Promise<import('./bindings/CronJobs').CronJobs> =>
  api(`/api/apps/${slug}/cron`).then((r) => r.json())

/** `size` walks every volume on the host: seconds, not milliseconds. */
export const fetchVolumes = (
  slug: string,
  size = false,
): Promise<import('./bindings/Volume').Volume[]> =>
  api(`/api/apps/${slug}/volumes${size ? '?size=true' : ''}`).then((r) => r.json())

export const deploy = (slug: string) => api(`/api/apps/${slug}/deploy`, { method: 'POST' })

export const isActive = (status: Status) => status === 'queued' || status === 'running'

const rtf = new Intl.RelativeTimeFormat(t.locale, { numeric: 'auto' })
export function ago(iso: string): string {
  const s = (new Date(iso).getTime() - Date.now()) / 1000
  for (const [unit, size] of [
    ['day', 86400],
    ['hour', 3600],
    ['minute', 60],
  ] as const) {
    if (Math.abs(s) >= size) return rtf.format(Math.round(s / size), unit)
  }
  return t.kit.now
}

export const fetchGitHub = (): Promise<import('./bindings/GitHub').GitHub> =>
  api('/api/github').then((r) => r.json())

export const fetchVersion = (): Promise<Version> => api('/api/version').then((r) => r.json())
export const fetchGitLab = (): Promise<GitLab> => api('/api/gitlab').then((r) => r.json())

/** Creates the GitHub App: GitHub's manifest flow wants a real form POST. */
export async function connectGitHub() {
  const { action, manifest } = await api(
    `/api/github/manifest?origin=${encodeURIComponent(window.location.origin)}`,
  ).then((r) => r.json())
  const form = document.createElement('form')
  form.method = 'post'
  form.action = action
  const input = document.createElement('input')
  input.type = 'hidden'
  input.name = 'manifest'
  input.value = manifest
  form.append(input)
  document.body.append(form)
  form.submit()
}
