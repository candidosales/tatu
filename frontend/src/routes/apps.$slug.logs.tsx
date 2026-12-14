import { createFileRoute } from '@tanstack/react-router'
import { Logs } from '../pages/AppPage'

export const Route = createFileRoute('/apps/$slug/logs')({ component: Logs })
