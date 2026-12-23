import { createFileRoute } from '@tanstack/react-router'
import { Backups } from '../pages/Backups'

export const Route = createFileRoute('/server_/backups')({ component: Backups })
