// Run against the last site build, or against the deployed Worker with --live.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import worker from './index.mjs';

const live = process.argv.includes('--live');
const read = (path) => readFileSync(new URL('../dist/' + path, import.meta.url), 'utf8');
const llms = read('llms.txt');
const full = read('llms-full.txt');
const endpoint = 'https://tatu-docs-mcp.candidosg.workers.dev/api/mcp';
const site = 'https://candidosales.github.io/tatu/';
assert(llms.includes(endpoint));
assert(llms.includes(site + 'llms-full.txt'));
const pages = readdirSync(new URL('../src/content/docs/', import.meta.url))
	.filter(file => file.endsWith('.md'));
for (const file of pages) {
	const slug = file.slice(0, -3);
	const html = read(slug + '/index.html');
	assert(llms.includes(site + file), file);
	assert(html.includes('href="/tatu/' + file + '"'), file);
	assert(html.includes('type="text/markdown"'), file);
	const md = read(file);
	assert(md.includes(site + 'llms.txt') && !md.includes('Copy page'), file);
	assert(full.includes(md.match(/^# .+$/m)[0]), file);
}
assert(read('quickstart.md').includes('127.0.0.1:8080:80'));

async function rpc(method, params = {}) {
	const request = new Request(endpoint, {
		method: 'POST',
		headers: { 'Content-Type': 'application/json', Accept: 'application/json, text/event-stream' },
		body: JSON.stringify({ jsonrpc: '2.0', id: 1, method, params }),
	});
	const response = await (live ? fetch(request) : worker.fetch(request));
	assert.equal(response.status, 200);
	const { result, error } = await response.json();
	assert(!error && !result.isError, JSON.stringify(error || result));
	return result;
}
async function call(name, args = {}) {
	const result = await rpc('tools/call', { name, arguments: args });
	return JSON.parse(result.content[0].text);
}
const info = await rpc('initialize', {
	protocolVersion: '2025-11-25', capabilities: {}, clientInfo: { name: 'docs-check', version: '1' },
});
assert.equal(info.serverInfo.name, 'tatu-docs');
const { tools } = await rpc('tools/list');
assert.deepEqual(tools.map(t => t.name).sort(), ['fetch', 'list_pages', 'search']);
const listing = await call('list_pages');
assert.deepEqual(listing.pages.map(p => p.url).sort(), pages.map(p => site + p.slice(0, -3) + '/').sort());
for (const [query, slug] of [['rollback', 'apps'], ['GitLab OAuth', 'git'], ['pg_restore', 'backups']]) {
	const { results } = await call('search', { query });
	const hit = results.find(r => r.url.startsWith(site + slug + '/'));
	assert(hit, query);
	const section = await call('fetch', { id: hit.id });
	assert(section.text.length > 50, query);
}
assert((await call('fetch', { id: '/tatu/mcp/' })).text.includes('codex mcp add tatu-docs'));
console.log('Verified', pages.length, 'Markdown exports and', live ? 'live' : 'local', 'MCP tools.');
