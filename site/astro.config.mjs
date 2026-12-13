// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

export default defineConfig({
	site: 'https://candidosales.github.io',
	base: '/tatu',
	integrations: [
		starlight({
			title: 'tatu',
			logo: { src: './src/assets/tatu.png' },
			favicon: '/favicon.ico',
			social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/candidosales/tatu' }],
			editLink: { baseUrl: 'https://github.com/candidosales/tatu/edit/main/site/' },
			expressiveCode: {
				themes: ['starlight-dark', 'rose-pine-dawn'],
				styleOverrides: { borderRadius: '0.75rem', borderColor: 'var(--sl-color-gray-5)' },
			},
			components: { Footer: './src/components/Footer.astro' },
			customCss: [
				'@fontsource-variable/bricolage-grotesque',
				'@fontsource-variable/geist',
				'@fontsource-variable/geist-mono',
				'./src/styles/tatu.css',
			],
			sidebar: [
				{ label: 'Start', items: ['install', 'configuration', 'cli'] },
				{ label: 'Guides', items: ['apps', 'databases', 'alerts', 'server', 'migrate-from-dokploy'] },
				{ label: 'Reference', items: ['architecture', 'benchmark', { label: 'Changelog', link: 'https://github.com/candidosales/tatu/blob/main/CHANGELOG.md' }] },
			],
		}),
	],
});
