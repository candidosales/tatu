import { fileURLToPath } from 'node:url';
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import {
	indexCache, llmsOutputs, loadBuiltPage, readBuiltHtml, writeLlmsFiles, writeSiteIndex,
} from 'ondocs/integration';

// Use the build API to avoid shipping the Ask AI dialog or a model client.
const mcp = 'https://tatu-docs-mcp.candidosg.workers.dev/api/mcp';

/** @type {import('astro').AstroConfig} */
let config;

/** @type {import('astro').AstroIntegration} */
export const agentDocs = {
	name: 'tatu-agent-docs',
	hooks: {
		'astro:config:done'({ config: resolved }) {
			config = resolved;
		},
		'astro:server:setup'({ server }) {
			// The production Markdown comes from rendered HTML. Preview source in dev.
			server.middlewares.use((req, res, next) => {
				const path = req.url?.split('?')[0].replace(/^\/+/, '');
				const slug = path?.match(/^(?:tatu\/)?([a-z0-9-]+)\.md$/)?.[1];
				if (!slug) return next();
				readFile(new URL(`./src/content/docs/${slug}.md`, config.root), 'utf8').then((text) => {
					res.setHeader('Content-Type', 'text/markdown; charset=utf-8');
					res.end(text);
				}, () => next());
			});
		},
		async 'astro:build:done'({ dir, pages, logger }) {
			const base = config.base.replace(/\/$/, '') + '/';
			const out = fileURLToPath(dir);
			const documents = [];
			const copies = [];
			for (const { pathname } of pages) {
				const path = pathname.replace(/^\/|\/$/g, '');
				if (!path || path === '404') continue;
				const html = await readBuiltHtml(out, path);
				const page = html && loadBuiltPage(html, {
					url: base + path + '/',
					contentSelector: '[data-pagefind-body]',
					ignoreSelector: '[data-pagefind-ignore], .sr-only',
					markdown: true,
				});
				if (!page || !page.page) continue;
				documents.push(page.document);
				copies.push(page.page);
			}
			if (!documents.length) throw new Error('No Starlight docs found');
			await writeSiteIndex({
				documents, embeddingModel: null, options: {},
				file: join(out, 'ask-index.json'), name: 'ask-index.json',
				cache: indexCache(fileURLToPath(config.root), 'tatu.json'), log: logger,
			});
			await writeLlmsFiles({
				pages: copies, dir: out, label: 'dist', log: logger,
				site: { title: 'Tatu', description: 'Deploy and manage Docker Compose apps on one server.', url: config.site, base, mcp },
				outputs: llmsOutputs(true), linkPages: 'directory',
			});
		},
	},
};
