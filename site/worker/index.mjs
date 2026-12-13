import { createMcpHandler, memoryRateLimit } from 'ondocs/server';
import index from '../dist/ask-index.json' with { type: 'json' };

// Only public documentation is bundled. This Worker never connects to a Tatu panel.
const docs = createMcpHandler({
	index,
	name: 'tatu-docs',
	siteName: 'Tatu documentation',
	siteUrl: 'https://candidosales.github.io',
	rateLimit: memoryRateLimit({ limit: 60, trustedHeader: 'cf-connecting-ip' }),
});

export default {
	fetch(request) {
		if (new URL(request.url).pathname !== '/api/mcp') {
			return new Response('Tatu documentation MCP is available at /api/mcp', { status: 404 });
		}
		return docs(request);
	},
};
