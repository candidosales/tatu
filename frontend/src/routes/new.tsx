import { createFileRoute } from '@tanstack/react-router'
import { NewApp } from '../pages/NewApp'

export const Route = createFileRoute('/new')({ component: NewApp })
