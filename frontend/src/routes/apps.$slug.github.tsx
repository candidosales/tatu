import { createFileRoute } from '@tanstack/react-router'
import { GitHub } from '../pages/AppPage'

export const Route = createFileRoute('/apps/$slug/github')({ component: GitHub })
