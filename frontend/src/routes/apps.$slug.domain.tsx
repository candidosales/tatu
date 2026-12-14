import { createFileRoute } from '@tanstack/react-router'
import { Domain } from '../pages/AppPage'

export const Route = createFileRoute('/apps/$slug/domain')({ component: Domain })
