import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'

/** Streams a deployment log over SSE and refreshes the apps when it ends. */
export function LiveLog({ id, className = '' }: { id: number; className?: string }) {
  const [text, setText] = useState('')
  const pre = useRef<HTMLPreElement>(null)
  const queryClient = useQueryClient()

  useEffect(() => {
    const source = new EventSource(`/api/deployments/${id}/log`)
    source.onopen = () => setText('')
    source.onmessage = (e) => setText((t) => t + JSON.parse(e.data))
    source.addEventListener('end', () => {
      source.close()
      void queryClient.invalidateQueries({ queryKey: ['apps'] })
    })
    return () => source.close()
  }, [id, queryClient])

  useEffect(() => {
    pre.current?.scrollTo({ top: pre.current.scrollHeight })
  }, [text])

  return (
    <pre
      ref={pre}
      className={`font-mono text-xs leading-6 p-4 rounded-xl bg-term text-term-text overflow-auto whitespace-pre-wrap ${className}`}
    >
      {text || '…'}
    </pre>
  )
}
