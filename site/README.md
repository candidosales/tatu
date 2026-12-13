# Tatu documentation

From `site/`, use the pnpm version in `package.json` and run `pnpm install --frozen-lockfile`. The site is served under `/tatu/`.

- `pnpm dev` previews the site. Markdown links in development serve the source file.
- `pnpm docs:check` builds the static site, checks the Markdown exports and exercises the local documentation MCP handler. No credentials or model keys are needed.
- `pnpm preview` serves the production output. Try `/tatu/quickstart.md`, `/tatu/llms.txt` and `/tatu/llms-full.txt`. Copy page uses the same Markdown as the link.

The ondocs build integration reads the rendered Starlight content marked for Pagefind. Reader controls are excluded from both indexes. The homepage and 404 page are excluded from the documentation exports. Keep the `ondocs` versions in the site and Worker packages aligned.

## Publish the documentation MCP server

The GitHub Pages workflow publishes the site from `main`. The Cloudflare Worker bundles a snapshot of `dist/ask-index.json` and requires a separate deployment when documentation changes. It exposes only `search`, `fetch` and `list_pages`. Never configure a Tatu panel URL, account token or model key for this Worker.

From `site/`, install the Worker toolchain once with `pnpm --dir worker install --frozen-lockfile`. Use `pnpm docs:dev` for local Cloudflare development. To publish with the authorized Cloudflare account, run `pnpm docs:deploy`. It rebuilds, runs the local checks, deploys `tatu-docs-mcp` and verifies the live endpoint. To check the existing deployment without publishing, run `node worker/check.mjs --live` after a site build.

If the Worker hostname changes, update the integration, the live test and the [MCP guide](src/content/docs/mcp.md) together.
