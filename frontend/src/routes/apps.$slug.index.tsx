import { createFileRoute } from '@tanstack/react-router'
import { Deploys } from '../pages/AppPage'

export const Route = createFileRoute('/apps/$slug/')({ component: Deploys })
