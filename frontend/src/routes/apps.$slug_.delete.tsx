import { createFileRoute } from '@tanstack/react-router'
import { slugParams } from '../slug'
import { DeleteApp } from '../pages/DeleteApp'

export const Route = createFileRoute('/apps/$slug_/delete')({
  component: DeleteApp,
  params: slugParams,
})
