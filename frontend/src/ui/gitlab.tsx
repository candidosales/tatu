import { useMutation } from '@tanstack/react-query'
import { useState } from 'react'
import { api, json } from '../api'
import { t } from '../i18n'
import { Card, Default, Row, Value } from './github'
import { Button, Copy, Input } from './kit'

const SCOPES = 'api read_repository'

/** GitLab's "Add new application" form, field by field, then its ID and secret back. */
export function GitLabConnect() {
  const [base, setBase] = useState('https://gitlab.com')
  const [id, setId] = useState('')
  const redirect = `${window.location.origin}/api/gitlab/callback`
  const connect = useMutation({
    mutationFn: async (form: FormData) => {
      const { authorize_url } = await api('/api/gitlab', {
        method: 'POST',
        ...json({ ...Object.fromEntries(form), origin: window.location.origin }),
      }).then((r) => r.json())
      window.location.assign(authorize_url)
    },
  })
  const site = base.trim().replace(/\/+$/, '')
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault()
        connect.mutate(new FormData(e.currentTarget))
      }}
    >
      <Card
        done={!!id.trim()}
        step={1}
        title="Applications → Add new application"
        href={`${site}/-/user_settings/applications`}
      >
        <Row label="GitLab URL">
          <Input
            name="base_url"
            value={base}
            onChange={(e) => setBase(e.target.value)}
            className="font-mono text-xs py-2"
            required
          />
        </Row>
        <Row label="Name">
          <Value>tatu</Value>
          <Copy text="tatu" />
        </Row>
        <Row label="Redirect URI">
          <Value>{redirect}</Value>
          <Copy text={redirect} />
        </Row>
        <Row label="Confidential">
          <Default>{t.gitlab.leaveChecked}</Default>
        </Row>
        <Row label="Scopes">
          <Value>{SCOPES}</Value>
        </Row>
      </Card>
      <div className="h-4" />
      <Card done={false} step={2} title={t.gitlab.paste} href={null}>
        <Row label="Application ID">
          <Input
            name="client_id"
            value={id}
            onChange={(e) => setId(e.target.value)}
            className="font-mono text-xs py-2"
            required
          />
        </Row>
        <Row label="Secret">
          <Input name="secret" type="password" className="font-mono text-xs py-2" required />
        </Row>
        <div className="py-4 flex items-center gap-4">
          <Button disabled={connect.isPending}>{t.gitlab.connect}</Button>
          {connect.error && <span className="text-xs text-bad">{connect.error.message}</span>}
        </div>
      </Card>
    </form>
  )
}
