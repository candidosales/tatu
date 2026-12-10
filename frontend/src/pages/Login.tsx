import { useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import { api, HttpError, json } from '../api'
import { t } from '../i18n'
import { Button, Input } from '../ui/kit'

/** After the password: a code from the app, or on first sign-in a QR code to add Tatu to it. */
type Step = { step: 'password' } | { step: 'code' } | { step: 'enroll'; qr: string; secret: string }

export function Login() {
  const navigate = useNavigate()
  const [step, setStep] = useState<Step>({ step: 'password' })
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  async function submit(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault()
    const form = Object.fromEntries(new FormData(e.currentTarget))
    setBusy(true)
    setError('')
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

  const code = (
    <Input
      key={step.step}
      name="code"
      inputMode="numeric"
      autoComplete="one-time-code"
      pattern="[0-9]{6}"
      maxLength={6}
      className="font-mono text-lg tracking-[0.4em]"
      required
      autoFocus
    />
  )

  return (
    <div className="min-h-screen grid md:grid-cols-2">
      <div className="bg-ink text-sand flex items-end p-12">
        <h1 className="font-serif text-7xl font-semibold">tatu</h1>
      </div>
      <div className="flex items-center justify-center p-6">
        <form onSubmit={submit} className="w-80 space-y-3">
          {step.step === 'password' && (
            <>
              <h2 className="font-serif text-2xl font-semibold mb-4">{t.login.title}</h2>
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
              <h2 className="font-serif text-2xl font-semibold mb-4">{t.login.code}</h2>
              {code}
            </>
          )}
          {step.step === 'enroll' && (
            <>
              <h2 className="font-serif text-2xl font-semibold mb-4">{t.login.enroll}</h2>
              <img
                src={step.qr}
                alt=""
                className="size-44 bg-white p-2 rounded-xl ring-1 ring-line"
              />
              <p className="font-mono text-xs select-all">
                {step.secret.match(/.{4}/g)?.join(' ')}
              </p>
              {code}
            </>
          )}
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
