import type { ButtonHTMLAttributes, InputHTMLAttributes } from 'react'
import { isActive } from '../api'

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

export function Square({ status }: { status: string }) {
  const color = isActive(status) ? 'bg-run' : status === 'failed' ? 'bg-bad' : 'bg-ok'
  return <span className={`size-3 rounded-sm ${color}`} />
}
