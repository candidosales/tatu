import { useNavigate } from '@tanstack/react-router'
import { useEffect, useRef, useState } from 'react'
import { api, HttpError, json } from '../api'
import art from '../assets/login.webp'
import { t } from '../i18n'
import { LangMenu } from '../ui/LangMenu'
import { Button, calm, Copy, Input } from '../ui/kit'

/** After the password: a code from the app, or on first sign-in a QR code to add Tatu to it. */
type Step = { step: 'password' } | { step: 'code' } | { step: 'enroll'; qr: string; secret: string }

export function Login() {
  const navigate = useNavigate()
  const [step, setStep] = useState<Step>({ step: 'password' })
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [digits, setDigits] = useState('')
  const [focused, setFocused] = useState(false)
  const boxes = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!error || !boxes.current || calm()) return
    boxes.current.animate(
      [0, -6, 5, -3, 2, 0].map((x) => ({ transform: `translateX(${x}px)` })),
      { duration: 320, easing: 'cubic-bezier(0.23, 1, 0.32, 1)' },
    )
  }, [error])

  async function submit(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault()
    const form = Object.fromEntries(new FormData(e.currentTarget))
    setBusy(true)
    setError('')
    setDigits('')
    try {
      if (step.step === 'password') {
        setStep(await api('/api/session', { method: 'POST', ...json(form) }).then((r) => r.json()))
      } else {
        await api('/api/session/totp', { method: 'POST', ...json(form) })
        void navigate({ to: '/' })
      }
    } catch (err) {
      const wrongPassword = err instanceof HttpError && err.status === 401
      if (wrongPassword && step.step !== 'password') setStep({ step: 'password' })
      setError(
        wrongPassword && step.step === 'password'
          ? t.login.wrong
          : err instanceof Error
            ? err.message
            : String(err),
      )
    } finally {
      setBusy(false)
    }
  }

  // One real input (keeps paste and one-time-code autofill) drawn as six boxes; the sixth digit submits.
  const code = (
    <div ref={boxes} className="relative flex gap-2">
      {Array.from({ length: 6 }, (_, i) => (
        <span
          key={i}
          className={`flex-1 h-12 rounded-lg bg-white grid place-items-center font-mono text-lg ${focused && i === Math.min(digits.length, 5) ? 'ring-2 ring-ink' : `ring-1 ${error ? 'ring-bad' : 'ring-line'}`}`}
        >
          {digits[i] && <span className="animate-digit">{digits[i]}</span>}
        </span>
      ))}
      <input
        key={step.step}
        name="code"
        value={digits}
        onChange={(e) => {
          const v = e.target.value.replace(/\D/g, '').slice(0, 6)
          setDigits(v)
          if (v.length === 6) e.target.form?.requestSubmit()
        }}
        onFocus={() => setFocused(true)}
        onBlur={() => setFocused(false)}
        inputMode="numeric"
        autoComplete="one-time-code"
        pattern="[0-9]{6}"
        aria-label={t.login.code}
        className="absolute inset-0 w-full bg-transparent text-transparent caret-transparent outline-none cursor-text"
        required
        autoFocus
      />
    </div>
  )

  return (
    <div className="min-h-screen grid md:grid-cols-2 relative">
      <div className="absolute top-6 inset-e-6 z-10">
        <LangMenu />
      </div>
      <div className="relative min-h-64 overflow-hidden flex items-end p-12">
        <img src={art} alt="" className="absolute inset-0 size-full object-cover object-top" />
        <h1 className="relative font-display tracking-tight text-7xl font-bold">tatu</h1>
      </div>
      <div className="flex items-center justify-center p-6">
        <form onSubmit={submit} className="w-80 space-y-3">
          <div key={step.step} className="space-y-3 animate-step">
            {step.step === 'password' && (
              <>
                <h2 className="font-display tracking-tight text-2xl font-bold mb-4">
                  {t.login.title}
                </h2>
                <Input
                  name="email"
                  type="email"
                  placeholder={t.login.email}
                  autoComplete="username"
                  required
                  autoFocus
                />
                <Input
                  name="password"
                  type="password"
                  placeholder={t.login.password}
                  autoComplete="current-password"
                  required
                />
              </>
            )}
            {step.step === 'code' && (
              <>
                <h2 className="font-display tracking-tight text-2xl font-bold mb-4">
                  {t.login.code}
                </h2>
                {code}
              </>
            )}
            {step.step === 'enroll' && (
              <>
                <h2 className="font-display tracking-tight text-2xl font-bold mb-4">
                  {t.login.enroll}
                </h2>
                <img
                  src={step.qr}
                  alt=""
                  className="size-44 bg-white p-2 rounded-xl ring-1 ring-line"
                />
                <div className="rounded-xl bg-white ring-1 ring-line p-3 space-y-2">
                  <div className="flex items-center gap-2">
                    <span className="text-xs text-muted me-auto">{t.login.key}</span>
                    <Copy text={step.secret} />
                  </div>
                  <p className="font-mono text-sm select-all">
                    {step.secret.match(/.{4}/g)?.join(' ')}
                  </p>
                  <p className="text-xs text-muted">{t.login.keepKey}</p>
                </div>
                {code}
              </>
            )}
          </div>
          {error && <p className="text-bad text-xs">{error}</p>}
          <Button className="w-full" disabled={busy}>
            {step.step === 'enroll' ? t.login.activate : t.login.title}
          </Button>
          {step.step !== 'password' && (
            <button
              type="button"
              onClick={() => (setStep({ step: 'password' }), setError(''))}
              className="block text-xs text-muted hover:text-ink cursor-pointer"
            >
              {t.login.back}
            </button>
          )}
        </form>
      </div>
    </div>
  )
}
