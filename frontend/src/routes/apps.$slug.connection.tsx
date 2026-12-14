import { createFileRoute } from '@tanstack/react-router'
import { Connection } from '../ui/database'

export const Route = createFileRoute('/apps/$slug/connection')({ component: Connection })
