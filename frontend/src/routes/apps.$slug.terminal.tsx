import { createFileRoute } from '@tanstack/react-router'
import { Terminal } from '../pages/Terminal'

export const Route = createFileRoute('/apps/$slug/terminal')({ component: Terminal })
