import { createFileRoute } from '@tanstack/react-router'
import { Alerts } from '../pages/Alerts'

export const Route = createFileRoute('/server_/alerts')({ component: Alerts })
