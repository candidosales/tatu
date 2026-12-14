import { createFileRoute } from '@tanstack/react-router'
import { Env } from '../pages/AppPage'

export const Route = createFileRoute('/apps/$slug/variables')({ component: Env })
