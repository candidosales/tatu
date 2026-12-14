// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import { agentDocs } from './agent-docs.mjs';
import { socialImage } from './src/social-image.mjs';

export default defineConfig({
	site: 'https://candidosales.github.io',
	base: '/tatu',
	integrations: [
		starlight({
			title: 'tatu',
			head: socialImage,
			logo: { src: './src/assets/tatu.png' },
			favicon: '/favicon.ico',
			social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/candidosales/tatu' }],
			editLink: { baseUrl: 'https://github.com/candidosales/tatu/edit/main/site/' },
			expressiveCode: {
				themes: ['starlight-dark', 'rose-pine-dawn'],
				styleOverrides: { borderRadius: '0.75rem', borderColor: 'var(--sl-color-gray-5)' },
			},
			components: { PageTitle: './src/components/PageTitle.astro', Footer: './src/components/Footer.astro' },
			customCss: [
				'@fontsource-variable/bricolage-grotesque',
				'@fontsource-variable/geist',
				'@fontsource-variable/geist-mono',
				'./src/styles/tatu.css',
			],
			sidebar: [
				{ label: 'Getting started', items: ['install', 'quickstart', 'migrate-from-dokploy'] },
				{ label: 'Applications', items: ['git', 'apps', 'domains', 'databases', 'cron'] },
				{ label: 'Operations', items: ['alerts', 'server', 'backups', 'maintenance', 'troubleshooting'] },
				{ label: 'Reference', items: ['mcp', 'configuration', 'cli', 'architecture', 'benchmark', { label: 'Changelog', link: 'https://github.com/candidosales/tatu/blob/main/CHANGELOG.md' }] },
			],
		}),
		agentDocs,
	],
});
