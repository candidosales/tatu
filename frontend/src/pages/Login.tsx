import { useNavigate } from '@tanstack/react-router'
import { useState } from 'react'
import { api, HttpError, json } from '../api'
import { Button, Input } from '../ui/kit'

export function Login() {
  const navigate = useNavigate()
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  async function submit(e: React.FormEvent<HTMLFormElement>) {
    e.preventDefault()
    const form = new FormData(e.currentTarget)
    setBusy(true)
    try {
      await api('/api/session', { method: 'POST', ...json(Object.fromEntries(form)) })
      void navigate({ to: '/' })
    } catch (err) {
      setError(
        err instanceof HttpError && err.status === 401 ? 'Email ou senha incorretos.' : String(err),
      )
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="min-h-screen grid md:grid-cols-2">
      <div className="bg-ink text-sand flex items-end p-12">
        <h1 className="font-serif text-7xl font-semibold">tatu</h1>
      </div>
      <div className="flex items-center justify-center p-6">
        <form onSubmit={submit} className="w-80 space-y-3">
          <h2 className="font-serif text-2xl font-semibold mb-4">Entrar</h2>
          <Input
            name="email"
            type="email"
            placeholder="email"
            autoComplete="username"
            required
            autoFocus
          />
          <Input
            name="password"
            type="password"
            placeholder="senha"
            autoComplete="current-password"
            required
          />
          {error && <p className="text-bad text-xs">{error}</p>}
          <Button className="w-full" disabled={busy}>
            Entrar
          </Button>
        </form>
      </div>
    </div>
  )
}
