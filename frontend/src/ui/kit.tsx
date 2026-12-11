import { useState, type ButtonHTMLAttributes, type InputHTMLAttributes } from 'react'
import { ago, isActive } from '../api'
import type { Deployment } from '../bindings/Deployment'
import { t } from '../i18n'

export const Button = ({
  ghost,
  className = '',
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { ghost?: boolean }) => (
  <button
    {...props}
    className={`px-5 py-2.5 rounded-full disabled:opacity-50 cursor-pointer ${ghost ? 'ring-1 ring-[#d8cdbb] hover:bg-white' : 'bg-ink text-sand hover:bg-black'} ${className}`}
  />
)

export const Input = ({ className = '', ...props }: InputHTMLAttributes<HTMLInputElement>) => (
  <input
    {...props}
    className={`w-full rounded-xl bg-white ring-1 ring-line px-4 py-3 outline-none focus:ring-ink ${className}`}
  />
)

export function Dot({ status }: { status?: string }) {
  const color = !status
    ? 'bg-line'
    : isActive(status)
      ? 'bg-run'
      : status === 'failed'
        ? 'bg-bad'
        : 'bg-ok'
  return (
    <span className="relative flex size-2.5 shrink-0">
      {status && isActive(status) && (
        <span className={`absolute inset-0 rounded-full animate-ping opacity-60 ${color}`} />
      )}
      <span className={`size-2.5 rounded-full ${color}`} />
    </span>
  )
}

export function Square({ d }: { d: Deployment }) {
  const active = isActive(d.status)
  const failed = d.status === 'failed'
  const color = active ? 'bg-run' : failed ? 'bg-bad' : 'bg-ok'
  const secs =
    d.started_at && d.finished_at
      ? Math.round((Date.parse(d.finished_at) - Date.parse(d.started_at)) / 1000)
      : null
  const took =
    secs === null
      ? null
      : secs < 60
        ? `${secs}s`
        : `${Math.floor(secs / 60)}m ${String(secs % 60).padStart(2, '0')}s`
  return (
    <span tabIndex={0} className="group relative outline-none">
      <span
        className={`block size-3 rounded-sm ${color} group-hover:ring-2 group-focus:ring-2 ring-ink/30 ring-offset-1`}
      />
      <span className="invisible group-hover:visible group-focus:visible absolute bottom-full -left-2 mb-2 z-10 whitespace-nowrap rounded-lg bg-term text-term-text px-2.5 py-1.5 after:absolute after:top-full after:left-3 after:border-4 after:border-transparent after:border-t-term">
        <b className={active ? 'text-run' : failed ? 'text-[#e08a75]' : 'text-[#9fc38f]'}>
          #{d.id} {active ? t.apps.deploying : failed ? t.apps.failed : t.apps.live}
        </b>
        {' · '}
        {d.trigger}
        {d.commit && <span className="font-mono"> {d.commit.slice(0, 7)}</span>}
        {' · '}
        {ago(d.created_at)}
        {took && ` · ${took}`}
      </span>
    </span>
  )
}

export function Copy({ text }: { text: string | (() => Promise<string>) }) {
  const [done, setDone] = useState(false)
  return (
    <button
      type="button"
      onClick={async () => {
        await navigator.clipboard.writeText(typeof text === 'string' ? text : await text())
        setDone(true)
      }}
      className="shrink-0 px-3.5 py-1.5 rounded-full ring-1 ring-[#d8cdbb] text-xs cursor-pointer hover:bg-white"
    >
      {done ? t.kit.copied : t.kit.copy}
    </button>
  )
}

export const Eye = ({ open, onClick }: { open: boolean; onClick: () => void }) => (
  <button
    type="button"
    onClick={onClick}
    aria-label={open ? t.kit.hide : t.kit.show}
    className="shrink-0 grid place-items-center size-8 rounded-full ring-1 ring-[#d8cdbb] cursor-pointer hover:bg-white"
  >
    <svg viewBox="0 0 24 24" className="size-4" fill="none" stroke="currentColor" strokeWidth="1.8">
      <path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12Z" />
      <circle cx="12" cy="12" r="3" />
      {open && <path d="M3 3l18 18" />}
    </svg>
  </button>
)

export const MASK = '••••••••••••••••'
