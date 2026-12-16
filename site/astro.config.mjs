// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import { agentDocs } from './agent-docs.mjs';
import { socialImage } from './src/social-image.mjs';

export default defineConfig({
	site: 'https://candidosales.github.io',
	base: '/tatu',
	redirects: { '/pt-br': '/tatu/', '/es': '/tatu/' },
	integrations: [
		starlight({
			title: 'tatu',
			head: socialImage,
			logo: { src: './src/assets/tatu.png' },
			favicon: '/favicon.ico',
			locales: {
				root: { label: 'English', lang: 'en' },
				'pt-br': { label: 'Português', lang: 'pt-BR' },
				es: { label: 'Español', lang: 'es' },
			},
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
				{ label: 'Getting started', translations: { 'pt-BR': 'Primeiros passos', es: 'Primeros pasos' }, items: ['install', 'quickstart', 'migrate-from-dokploy'] },
				{ label: 'Applications', translations: { 'pt-BR': 'Aplicações', es: 'Aplicaciones' }, items: ['git', 'apps', 'domains', 'databases', 'cron'] },
				{ label: 'Operations', translations: { 'pt-BR': 'Operação', es: 'Operación' }, items: ['alerts', 'server', 'backups', 'maintenance', 'troubleshooting'] },
				{ label: 'Reference', translations: { 'pt-BR': 'Referência', es: 'Referencia' }, items: ['mcp', 'configuration', 'cli', 'architecture', 'benchmark', { label: 'Changelog', translations: { 'pt-BR': 'Histórico de versões', es: 'Historial de versiones' }, link: 'https://github.com/candidosales/tatu/blob/main/CHANGELOG.md' }] },
			],
		}),
		agentDocs,
	],
});
