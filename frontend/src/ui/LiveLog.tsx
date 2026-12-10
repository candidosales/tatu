import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'

/** Streams a log over SSE; a deploy log ends with an `end` event that refreshes the apps. */
export function LiveLog({ url, className = '' }: { url: string; className?: string }) {
  const [text, setText] = useState('')
  const pre = useRef<HTMLPreElement>(null)
  const queryClient = useQueryClient()

  useEffect(() => {
    const source = new EventSource(url)
    source.onopen = () => setText('')
    source.onmessage = (e) => setText((t) => t + JSON.parse(e.data))
    source.addEventListener('end', () => {
      source.close()
      void queryClient.invalidateQueries({ queryKey: ['apps'] })
    })
    return () => source.close()
  }, [url, queryClient])

  useEffect(() => {
    pre.current?.scrollTo({ top: pre.current.scrollHeight })
  }, [text])

  // Selecting text copies it, like a terminal.
  const [copied, setCopied] = useState(false)
  const copy = () => {
    const text = window.getSelection()?.toString()
    if (!text) return
    void navigator.clipboard.writeText(text).then(() => {
      setCopied(true)
      setTimeout(() => setCopied(false), 1200)
    })
  }

  return (
    <div className="relative">
      {copied && (
        <span className="absolute top-3 right-4 px-3 py-1 rounded-full bg-sand text-ink text-xs">
          Copiado
        </span>
      )}
      <pre
        ref={pre}
        onMouseUp={copy}
        className={`font-mono text-xs leading-6 p-4 rounded-xl bg-term text-term-text overflow-auto whitespace-pre-wrap ${className}`}
      >
        {text || '…'}
      </pre>
    </div>
  )
}
