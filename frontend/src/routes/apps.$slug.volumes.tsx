import { createFileRoute } from '@tanstack/react-router'
import { Volumes } from '../pages/Volumes'

export const Route = createFileRoute('/apps/$slug/volumes')({ component: Volumes })
