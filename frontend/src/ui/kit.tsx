import {
  useEffect,
  useRef,
  useState,
  type ButtonHTMLAttributes,
  type InputHTMLAttributes,
} from 'react'
import { ago, isActive } from '../api'
import type { Deployment } from '../bindings/Deployment'
import type { Status } from '../bindings/Status'
import { t } from '../i18n'

/** For motion run from script; CSS animations follow the media query in index.css. */
export const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches

export const Button = ({
  ghost,
  className = '',
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { ghost?: boolean }) => (
  <button
    {...props}
    className={`px-5 py-2.5 rounded-full disabled:opacity-50 cursor-pointer transition-[transform,background-color] duration-150 ease-(--ease-out) active:enabled:scale-97 ${ghost ? 'ring-1 ring-[#d8cdbb] hover:bg-white' : 'bg-ink text-sand hover:bg-black'} ${className}`}
  />
)

export const Input = ({ className = '', ...props }: InputHTMLAttributes<HTMLInputElement>) => (
  <input
    {...props}
    className={`w-full rounded-xl bg-white ring-1 ring-line px-4 py-3 outline-none focus:ring-ink ${className}`}
  />
)

export function Dot({ status }: { status?: Status }) {
  const color = !status
    ? 'bg-line'
    : isActive(status)
      ? 'bg-run'
      : status === 'failed'
        ? 'bg-bad'
        : 'bg-ok'
  // One pulse when a deploy ends, so the new state is noticed.
  const was = useRef(status)
  const [pulse, setPulse] = useState(false)
  useEffect(() => {
    if (was.current && isActive(was.current) && status && !isActive(status)) setPulse(true)
    was.current = status
  }, [status])
  return (
    <span className="relative flex size-2.5 shrink-0">
      {status && isActive(status) && (
        <span
          className={`absolute inset-0 rounded-full animate-ping motion-reduce:animate-none opacity-60 ${color}`}
        />
      )}
      {pulse && (
        <span
          onAnimationEnd={() => setPulse(false)}
          className={`absolute inset-0 rounded-full animate-done ${color}`}
        />
      )}
      <span className={`size-2.5 rounded-full transition-colors duration-300 ${color}`} />
    </span>
  )
}

export function Square({ d, fresh }: { d: Deployment; fresh?: boolean }) {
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
        className={`block size-3 rounded-sm transition-colors duration-300 ${fresh ? 'animate-land' : ''} ${color} group-hover:ring-2 group-focus:ring-2 ring-ink/30 ring-offset-1`}
      />
      <span className="opacity-0 translate-y-1 scale-97 pointer-events-none origin-[12px_100%] transition-[opacity,translate,scale] duration-125 ease-(--ease-out) group-hover:opacity-100 group-hover:translate-y-0 group-hover:scale-100 group-focus:opacity-100 group-focus:translate-y-0 group-focus:scale-100 absolute bottom-full -inset-s-2 mb-2 z-10 whitespace-nowrap rounded-lg bg-term text-term-text px-2.5 py-1.5 after:absolute after:top-full after:inset-s-3 after:border-4 after:border-transparent after:border-t-term">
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
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    if (!done && !failed) return
    const id = setTimeout(() => (setDone(false), setFailed(false)), 1500)
    return () => clearTimeout(id)
  }, [done, failed])
  const face =
    'col-start-1 row-start-1 inline-flex items-center gap-1 transition-[opacity,scale,filter] duration-150 ease-(--ease-out)'
  const off = 'opacity-0 scale-80 blur-[2px]'
  return (
    <button
      type="button"
      onClick={async () => {
        try {
          await navigator.clipboard.writeText(typeof text === 'string' ? text : await text())
          setDone(true)
        } catch {
          setFailed(true)
        }
      }}
      className="shrink-0 inline-grid justify-items-center px-3.5 py-1.5 rounded-full ring-1 ring-[#d8cdbb] text-xs cursor-pointer hover:bg-white transition-transform duration-150 ease-(--ease-out) active:scale-97"
    >
      <span aria-hidden={done} className={`${face} ${done ? off : ''} ${failed ? 'text-bad' : ''}`}>
        {failed ? t.apps.failed : t.kit.copy}
      </span>
      <span aria-hidden={!done} className={`${face} ${done ? '' : off}`}>
        <svg
          viewBox="0 0 24 24"
          className="size-3"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.6"
          strokeLinecap="round"
          strokeLinejoin="round"
        >
          <path d="M5 12.5l4.5 4.5L19 7.5" />
        </svg>
        {t.kit.copied}
      </span>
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
