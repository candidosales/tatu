export const LANGS = {
  en: 'English',
  ar: 'العربية',
  es: 'Español',
  fr: 'Français',
  de: 'Deutsch',
  pt: 'Português',
  ja: '日本語',
  zh: '简体中文',
  tr: 'Türkçe',
  ru: 'Русский',
} as const

export type Lang = keyof typeof LANGS

const isLang = (code: string | null): code is Lang => !!code && code in LANGS

const stored = localStorage.getItem('lang')
const browser = navigator.language.toLowerCase().split('-')[0]
export const lang: Lang = isLang(stored) ? stored : isLang(browser) ? browser : 'en'

/** Only the chosen language is downloaded. */
export const t = (await import(`./locales/${lang}.ts`)).default as import('./locales/pt').Messages
document.documentElement.lang = t.locale
document.documentElement.dir = lang === 'ar' ? 'rtl' : 'ltr'

/** Language changes are rare; a reload re-renders everything with the new strings. */
export function setLang(next: Lang) {
  localStorage.setItem('lang', next)
  location.reload()
}

/** A backend message like `caddy: ports_in_use` or `app_exists: blog`: known codes become text, the rest shows as is. */
export const tr = (message: string) =>
  message
    .split(': ')
    .map((part) => t.err[part] ?? part)
    .join(': ')
