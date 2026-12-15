import { createFileRoute } from '@tanstack/react-router'
import { slugParams } from '../slug'
import { AppPage } from '../pages/AppPage'

export const Route = createFileRoute('/apps/$slug')({
  component: AppPage,
  params: slugParams,
  validateSearch: (s: Record<string, unknown>): { service?: string } =>
    typeof s.service === 'string' ? { service: s.service } : {},
})
