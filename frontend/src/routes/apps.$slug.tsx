import { createFileRoute } from '@tanstack/react-router'
import { AppPage } from '../pages/AppPage'

export const Route = createFileRoute('/apps/$slug')({
  component: AppPage,
  validateSearch: (s: Record<string, unknown>): { service?: string } =>
    typeof s.service === 'string' ? { service: s.service } : {},
})
