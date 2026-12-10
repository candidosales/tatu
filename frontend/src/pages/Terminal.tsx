import { FitAddon } from '@xterm/addon-fit'
import { Terminal as XTerm } from '@xterm/xterm'
import '@xterm/xterm/css/xterm.css'
import { useQuery } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'
import { api } from '../api'
import { t } from '../i18n'
import { Button } from '../ui/kit'
import { useApp } from './AppPage'

export function Terminal() {
  const { slug } = useApp()
  const { data: services } = useQuery({
    queryKey: ['services', slug],
    queryFn: (): Promise<string[]> => api(`/api/apps/${slug}/services`).then((r) => r.json()),
  })
  const [picked, setPicked] = useState<string>()
  const [session, setSession] = useState(0)
  if (!services) return null
  if (!services.length) {
    return (
      <section className="rounded-2xl bg-white ring-1 ring-line px-6 py-5">
        {t.terminal.noContainers}
      </section>
    )
  }
  const service = picked && services.includes(picked) ? picked : services[0]
  return (
    <>
      {services.length > 1 && (
        <select
          value={service}
          onChange={(e) => setPicked(e.target.value)}
          className="mb-3 rounded-full ring-1 ring-line bg-white px-4 py-2"
        >
          {services.map((s) => (
            <option key={s}>{s}</option>
          ))}
        </select>
      )}
      <Shell
        key={`${service}-${session}`}
        slug={slug}
        service={service}
        reopen={() => setSession((n) => n + 1)}
      />
    </>
  )
}

function Shell({ slug, service, reopen }: { slug: string; service: string; reopen: () => void }) {
  const box = useRef<HTMLDivElement>(null)
  const [closed, setClosed] = useState(false)

  useEffect(() => {
    const term = new XTerm({
      cursorBlink: true,
      fontFamily: '"JetBrains Mono", monospace',
      fontSize: 13,
      theme: { background: '#1f1b16', foreground: '#d9cfbf', cursor: '#d9cfbf' },
    })
    const fit = new FitAddon()
    term.loadAddon(fit)
    term.open(box.current!)
    const scheme = location.protocol === 'https:' ? 'wss' : 'ws'
    const ws = new WebSocket(
      `${scheme}://${location.host}/api/apps/${slug}/terminal?service=${encodeURIComponent(service)}`,
    )
    ws.binaryType = 'arraybuffer'
    const size = () => {
      if (ws.readyState === WebSocket.OPEN)
        ws.send(JSON.stringify({ rows: term.rows, cols: term.cols }))
    }
    const encoder = new TextEncoder()
    ws.onopen = () => {
      size()
      term.focus()
    }
    ws.onmessage = (e) => term.write(new Uint8Array(e.data as ArrayBuffer))
    ws.onclose = () => setClosed(true)
    const input = term.onData((d) => ws.readyState === WebSocket.OPEN && ws.send(encoder.encode(d)))
    const resized = term.onResize(size)
    const observer = new ResizeObserver(() => fit.fit())
    observer.observe(box.current!)
    return () => {
      ws.onclose = null
      ws.close()
      input.dispose()
      resized.dispose()
      observer.disconnect()
      term.dispose()
    }
  }, [slug, service])

  return (
    <div className="relative rounded-2xl bg-term p-4">
      <div ref={box} className="h-[28rem]" />
      {closed && (
        <div className="absolute inset-0 rounded-2xl bg-term/80 flex items-center justify-center gap-4 text-term-text">
          {t.terminal.closed}
          <Button onClick={reopen}>{t.terminal.reopen}</Button>
        </div>
      )}
    </div>
  )
}
