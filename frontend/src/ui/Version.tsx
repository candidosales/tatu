import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { fetchVersion } from '../api'
import { t } from '../i18n'

/** `tatu 0.12.2 · abc1234` at the end of every signed-in page; click copies it for bug reports. */
export function Version({ className = '' }: { className?: string }) {
  const { data: v } = useQuery({ queryKey: ['version'], queryFn: fetchVersion })
  const [copied, setCopied] = useState(false)
  if (!v) return null
  const text = `tatu ${v.current} · ${v.build}`
  return (
    <button
      type="button"
      className={`text-xs text-muted hover:text-ink font-mono cursor-pointer ${className}`}
      onClick={() => {
        void navigator.clipboard.writeText(text)
        setCopied(true)
      }}
    >
      {copied ? t.kit.copied : text}
    </button>
  )
}
