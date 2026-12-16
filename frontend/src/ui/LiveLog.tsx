import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { tinykeys } from 'tinykeys'
import { t } from '../i18n'
import { calm } from './kit'

type Level = 'error' | 'warn' | 'info' | 'debug'
type Seg = { text: string; cls: string }
type Line = {
  plain: string
  segs: Seg[]
  service?: string
  time?: string
  when?: string
  label?: string
  level?: Level
}

const FG: Record<number, string> = {
  30: 'text-muted',
  31: 'text-[#e07a63]',
  32: 'text-[#8fb87d]',
  33: 'text-[#e0a64a]',
  34: 'text-[#8fa9c9]',
  35: 'text-[#c49ac0]',
  36: 'text-[#84b8b0]',
  37: 'text-sand',
}
const LEVEL_CLS: Record<Level, string> = {
  error: 'text-[#e07a63]',
  warn: 'text-[#e0a64a]',
  info: 'text-[#8fb87d]',
  debug: 'text-muted',
}
const ROW_CLS: Record<Level, string> = {
  error: 'bg-bad/15 shadow-[inset_3px_0_var(--color-bad)]',
  warn: 'shadow-[inset_3px_0_var(--color-run)]',
  info: '',
  debug: '',
}

/** Splits text with ANSI SGR escapes into styled runs; other escapes are dropped. */
function ansi(raw: string): Seg[] {
  const segs: Seg[] = []
  let fg = ''
  let bold = false
  let faint = false
  let at = 0
  const push = (text: string) => {
    if (!text) return
    // Faint and italic both read as muted: tracing writes its field keys that way.
    const color = fg || (bold ? 'text-sand' : faint ? 'text-muted' : '')
    segs.push({ text, cls: `${color} ${bold ? 'font-semibold' : ''}` })
  }
  // oxlint-disable-next-line no-control-regex
  for (const m of raw.matchAll(/\x1b\[([\d;?]*)([A-Za-z])/g)) {
    push(raw.slice(at, m.index))
    at = m.index + m[0].length
    if (m[2] !== 'm') continue
    const codes = m[1] ? m[1].split(';').map(Number) : [0]
    for (let i = 0; i < codes.length; i++) {
      const c = codes[i]
      if (c === 0) [fg, bold, faint] = ['', false, false]
      else if (c === 1) bold = true
      else if (c === 2 || c === 3) faint = true
      else if (c === 22 || c === 23) [bold, faint] = [false, false]
      else if (c === 39) fg = ''
      else if (c === 38 || c === 48) i += codes[i + 1] === 5 ? 2 : 4
      else if ((c >= 30 && c <= 37) || (c >= 90 && c <= 97)) fg = FG[c % 60]
    }
  }
  push(raw.slice(at))
  return segs
}

/** Drops the first `n` visible characters. */
function drop(segs: Seg[], n: number): Seg[] {
  const out: Seg[] = []
  for (const s of segs) {
    if (n >= s.text.length) n -= s.text.length
    else {
      out.push({ ...s, text: s.text.slice(n) })
      n = 0
    }
  }
  return out
}

const DOCKER = /^(\S+?)(?:-\d+)?\s+\| (\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d+Z) ?/
const STAMP = /^\[?\d{4}-\d\d-\d\d[T ]\d\d:\d\d:\d\d[.,\d]*(?:Z|[+-]\d\d:?\d\d)?\]?\s*/
const LEVEL =
  /^\[?(fatal|panic|critical|crit|error|err|warning|warn|info|http|debug|trace)\]?(?::|\s|$)\s*/i
const LOOSE = /\b(fatal|panic|error|warn(?:ing)?)\b/i

function levelOf(word: string): Level {
  const w = word.toLowerCase()
  if (w.startsWith('warn')) return 'warn'
  if (w === 'debug' || w === 'trace') return 'debug'
  if (w === 'info' || w === 'http') return 'info'
  return 'error'
}

function parse(raw: string): Line {
  let segs = ansi(raw)
  const plain = segs.map((s) => s.text).join('')
  const line: Line = { plain, segs }
  let rest = plain
  const cut = (n: number) => {
    segs = drop(segs, n)
    rest = rest.slice(n)
  }
  const d = DOCKER.exec(rest)
  if (d) {
    const date = new Date(d[2].slice(0, 23) + 'Z')
    line.service = d[1]
    line.time = date.toLocaleTimeString(t.locale, { hour12: false })
    line.when = date.toLocaleString(t.locale)
    cut(d[0].length)
  }
  // The app's own timestamp repeats Docker's.
  const s = STAMP.exec(rest)
  if (s && line.time) cut(s[0].length)
  const l = LEVEL.exec(rest)
  if (l) {
    const w = l[1].toUpperCase()
    line.level = levelOf(w)
    line.label = w === 'WARNING' ? 'WARN' : w === 'ERR' ? 'ERROR' : w === 'CRITICAL' ? 'CRIT' : w
    cut(l[0].length)
  } else {
    const loose = LOOSE.exec(rest.slice(0, 60))
    if (loose) line.level = levelOf(loose[1])
  }
  line.segs = segs
  return line
}

// ponytail: reparses the kept tail on every chunk; incremental parsing if 5000 lines lag.
const MAX_LINES = 5000

/**
 * Streams a log over SSE; a deploy log ends with an `end` event that refreshes the apps.
 * `toolbar` adds error/warning jumps, a filter and a full-screen toggle.
 * `fill` stretches the box to the window's bottom.
 */
export function LiveLog({
  url,
  className = '',
  toolbar = false,
  fill = false,
}: {
  url: string
  className?: string
  toolbar?: boolean
  fill?: boolean
}) {
  const [text, setText] = useState('')
  const [q, setQ] = useState('')
  const box = useRef<HTMLDivElement>(null)
  const stick = useRef(true)
  const cursor = useRef<Record<string, number>>({})
  const queryClient = useQueryClient()
  const [full, setFull] = useState(false)

  useLayoutEffect(() => {
    if (!fill || full) return
    const b = box.current!
    const size = () => {
      const top = b.getBoundingClientRect().top + window.scrollY
      b.style.height = `${Math.max(240, window.innerHeight - top - 24)}px`
    }
    size()
    window.addEventListener('resize', size)
    return () => {
      window.removeEventListener('resize', size)
      b.style.height = ''
    }
  }, [fill, full])

  // Full screen grows out of the log box and shrinks back toward it.
  const shell = useRef<HTMLDivElement>(null)
  const origin = useRef('50% 50%')
  const leaving = useRef<Animation>(undefined)
  const expand = () => {
    const r = shell.current?.getBoundingClientRect()
    if (r) origin.current = `${r.left + r.width / 2}px ${r.top + r.height / 2}px`
    setFull(true)
  }
  const shrink = () => {
    if (!shell.current || calm()) return setFull(false)
    leaving.current = shell.current.animate(
      [
        { opacity: 1, transform: 'none' },
        { opacity: 0, transform: 'scale(.97)' },
      ],
      { duration: 160, easing: 'cubic-bezier(0.23, 1, 0.32, 1)', fill: 'forwards' },
    )
    leaving.current.onfinish = () => setFull(false)
  }
  useLayoutEffect(() => {
    const el = shell.current
    if (!el) return
    if (!full) {
      leaving.current?.cancel()
      el.style.transformOrigin = ''
      return
    }
    if (calm()) return
    el.style.transformOrigin = origin.current
    el.animate(
      [
        { opacity: 0, transform: 'scale(.96)' },
        { opacity: 1, transform: 'none' },
      ],
      {
        duration: 240,
        easing: 'cubic-bezier(0.32, 0.72, 0, 1)',
      },
    )
  }, [full])

  useEffect(() => {
    if (!full) return
    // An open <dialog> (palette, confirm) owns Escape.
    return tinykeys(
      window,
      { Escape: () => !document.querySelector('dialog[open]') && shrink() },
      { ignore: () => false },
    )
  }, [full])

  useEffect(() => {
    const source = new EventSource(url)
    source.onopen = () => setText('')
    source.onmessage = (e) =>
      setText((t) => {
        // Keep only the last MAX_LINES lines, so a followed log stays bounded.
        const next = t + JSON.parse(e.data)
        let i = next.length
        for (let n = 0; n <= MAX_LINES; n++) {
          i = next.lastIndexOf('\n', i - 1)
          if (i <= 0) return next
        }
        return next.slice(i + 1)
      })
    source.addEventListener('end', () => {
      source.close()
      void queryClient.invalidateQueries({ queryKey: ['apps'] })
    })
    return () => source.close()
  }, [url, queryClient])

  const lines = useMemo(() => {
    const raw = text.split('\n')
    if (raw[raw.length - 1] === '') raw.pop()
    // A carriage return redraws the line, like a progress bar.
    return raw.slice(-MAX_LINES).map((r) => parse(r.replace(/\r$/, '').split('\r').pop()!))
  }, [text])
  const shown = useMemo(() => {
    const needle = q.trim().toLowerCase()
    return needle ? lines.filter((l) => l.plain.toLowerCase().includes(needle)) : lines
  }, [lines, q])
  const many = new Set(lines.map((l) => l.service).filter(Boolean)).size > 1
  const errors = shown.filter((l) => l.level === 'error').length
  const warns = shown.filter((l) => l.level === 'warn').length

  // Follow new lines only while the reader sits at the bottom. Watching the content's size,
  // not the line count, also catches late reflows (web font load, wrap) and a resized box.
  const rows = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const b = box.current!
    const follow = new ResizeObserver(() => {
      if (stick.current) b.scrollTop = b.scrollHeight
    })
    follow.observe(rows.current!)
    follow.observe(b)
    return () => follow.disconnect()
  }, [])
  // Our own jump to the bottom reports its scroll a frame late, when more lines may have
  // landed; only a move up lets go, so that late event cannot.
  const last = useRef(0)
  const onScroll = () => {
    const b = box.current!
    const bottom = b.scrollHeight - b.scrollTop - b.clientHeight < 40
    stick.current = b.scrollTop < last.current ? bottom : stick.current || bottom
    last.current = b.scrollTop
  }

  const jump = (level: Level) => {
    const rows = box.current!.querySelectorAll<HTMLElement>(`[data-level=${level}]`)
    if (!rows.length) return
    const i = ((cursor.current[level] ?? -1) + 1) % rows.length
    cursor.current[level] = i
    rows[i].scrollIntoView({ block: 'center', behavior: 'smooth' })
  }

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
    <div ref={shell} className={full ? 'fixed inset-0 z-50 flex flex-col bg-term' : ''}>
      {toolbar && (
        <div
          className={`flex items-center gap-2 text-xs ${full ? 'px-4 py-3 border-b border-white/10' : 'mb-3'}`}
        >
          {errors > 0 && (
            <button
              onClick={() => jump('error')}
              className="px-3 py-1 rounded-full bg-bad text-white"
            >
              {t.log.errors(errors)} ↓
            </button>
          )}
          {warns > 0 && (
            <button
              onClick={() => jump('warn')}
              className="px-3 py-1 rounded-full bg-run text-white"
            >
              {t.log.warnings(warns)} ↓
            </button>
          )}
          <input
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder={t.log.filter}
            className={`ms-auto w-56 rounded-full px-4 py-1.5 outline-none ${full ? 'bg-white/10 text-sand ring-1 ring-white/15 focus:ring-sand' : 'bg-white ring-1 ring-line focus:ring-ink'}`}
          />
          <button
            onClick={full ? shrink : expand}
            title={full ? t.log.shrink : t.log.expand}
            aria-label={full ? t.log.shrink : t.log.expand}
            className={`size-8 rounded-full grid place-items-center text-base cursor-pointer ${full ? 'ring-1 ring-white/15 text-sand hover:bg-white/10' : 'ring-1 ring-line bg-white hover:ring-ink'}`}
          >
            {full ? '⤡' : '⤢'}
          </button>
        </div>
      )}
      <div className={`relative ${full ? 'flex-1 min-h-0 flex flex-col' : ''}`}>
        {copied && (
          <span className="absolute z-10 top-3 inset-e-4 px-3 py-1 rounded-full bg-sand text-ink text-xs">
            {t.kit.copied}
          </span>
        )}
        <div
          ref={box}
          onScroll={onScroll}
          onMouseUp={copy}
          className={`font-mono text-xs leading-5 py-3 bg-term text-term-text overflow-auto ${full ? 'flex-1 min-h-0' : `rounded-xl ${className}`}`}
        >
          <div ref={rows}>
            {shown.length === 0 && <div className="px-4">…</div>}
            {shown.map((l, i) => (
              <div
                key={i}
                data-level={l.level}
                className={`px-4 py-0.5 hover:bg-white/5 ${l.time ? 'grid grid-cols-[4rem_2.75rem_1fr] gap-3' : ''} ${l.level ? ROW_CLS[l.level] : ''}`}
              >
                {l.time && (
                  <>
                    <span className="text-muted" title={l.when}>
                      {l.time}
                    </span>
                    <span className={l.level ? LEVEL_CLS[l.level] : ''}>{l.label}</span>
                  </>
                )}
                <span className="whitespace-pre-wrap wrap-anywhere">
                  {many && <span className="text-muted">{l.service} </span>}
                  {l.segs.map((s, j) => (
                    <span key={j} className={s.cls}>
                      {s.text}
                    </span>
                  ))}
                </span>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  )
}
