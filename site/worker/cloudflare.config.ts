import { defineConfig } from 'cf/config';
import * as entrypoint from './index.mjs' with { type: 'cf-worker' };

export default defineConfig({
	worker: {
		name: 'tatu-docs-mcp',
		compatibilityDate: '2026-12-08',
		entrypoint,
	},
});
