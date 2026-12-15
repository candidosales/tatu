// Apart from api.ts: routes import this, and api.ts loads i18n, which needs the browser.
import { notFound } from '@tanstack/react-router'

/** App slugs as the server makes them. The `$slug` route param comes from a link
 * and goes into API paths: `../` or `?` in it would send a request elsewhere. */
export const isSlug = (s: string | undefined): s is string =>
  !!s && /^[a-z0-9][a-z0-9-]{0,62}$/.test(s)

export const slugParams = {
  parse: ({ slug }: { slug: string }) => {
    if (!isSlug(slug)) throw notFound()
    return { slug }
  },
}
