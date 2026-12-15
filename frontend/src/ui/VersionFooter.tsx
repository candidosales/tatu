import { useQuery } from '@tanstack/react-query'
import { useRouterState } from '@tanstack/react-router'
import { useState } from 'react'
import { fetchVersion } from '../api'
import { t } from '../i18n'

/** `tatu 0.12.2 · abc1234` under every signed-in page; click copies it for bug reports. */
export function VersionFooter() {
  const path = useRouterState({ select: (s) => s.location.pathname })
  // /login would 401 and bounce back to itself; the terminal fills the screen.
  const shown = path !== '/login' && !path.endsWith('/terminal')
  const { data: v } = useQuery({ queryKey: ['version'], queryFn: fetchVersion, enabled: shown })
  const [copied, setCopied] = useState(false)
  if (!shown || !v) return null
  const text = `tatu ${v.current} · ${v.build}`
  // -mt-6 eats most of the pages' py-10 so the version sits right under the content.
  return (
    <footer className="max-w-3xl mx-auto px-6 -mt-6 pb-8 flex justify-end">
      <button
        className="text-xs text-muted hover:text-ink font-mono cursor-pointer"
        onClick={() => {
          void navigator.clipboard.writeText(text)
          setCopied(true)
        }}
      >
        {copied ? t.kit.copied : text}
      </button>
    </footer>
  )
}
