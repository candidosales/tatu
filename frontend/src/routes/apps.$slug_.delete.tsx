import { createFileRoute } from '@tanstack/react-router'
import { DeleteApp } from '../pages/DeleteApp'

export const Route = createFileRoute('/apps/$slug_/delete')({ component: DeleteApp })
