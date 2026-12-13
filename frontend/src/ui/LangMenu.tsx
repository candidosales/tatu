import { LANGS, lang, setLang, t, type Lang } from '../i18n'

/** Native popover: Esc, click outside and focus come from the browser; anchor positioning puts it under the button. */
export function LangMenu() {
  return (
    <>
      <button
        type="button"
        popoverTarget="lang-menu"
        aria-label={t.account.language}
        className="flex items-baseline gap-1.5 text-muted text-xs cursor-pointer hover:text-ink [anchor-name:--lang]"
      >
        <svg
          width="14"
          height="14"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.8"
          className="self-center"
          aria-hidden
        >
          <path d="m5 8 6 6M4 14l6-6 2-3M2 5h12M7 2h1M22 22l-5-10-5 10M14 18h6" />
        </svg>
        <span>{lang.toUpperCase()}</span>
      </button>
      <ul
        id="lang-menu"
        popover="auto"
        className="m-0 w-52 p-1.5 rounded-2xl bg-white ring-1 ring-line shadow-[0_12px_32px_-12px_rgb(43_38_32/0.25)] text-sm text-ink origin-top animate-unfold [position-anchor:--lang] [position-area:block-end_span-inline-start] [margin-block-start:0.5rem]"
      >
        {(Object.entries(LANGS) as [Lang, string][]).map(([code, name]) => (
          <li key={code}>
            <button
              type="button"
              lang={code}
              onClick={() => code !== lang && setLang(code)}
              className={`w-full flex items-center gap-2 px-3 py-1.5 rounded-xl text-start cursor-pointer hover:bg-sand ${code === lang ? 'bg-sand' : ''}`}
            >
              <span className="me-auto">{name}</span>
              {code === lang && <span aria-hidden>✓</span>}
            </button>
          </li>
        ))}
      </ul>
    </>
  )
}
