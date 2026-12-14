const image = 'https://candidosales.github.io/tatu/og.png';
const alt = 'Tatu — Push to git. Your app is live. Lightweight deploys for your VPS.';

/** @type {{tag: 'meta', attrs: Record<string, string>}[]} */
export const socialImage = [
	{ tag: 'meta', attrs: { property: 'og:image', content: image } },
	{ tag: 'meta', attrs: { property: 'og:image:width', content: '1200' } },
	{ tag: 'meta', attrs: { property: 'og:image:height', content: '630' } },
	{ tag: 'meta', attrs: { property: 'og:image:alt', content: alt } },
	{ tag: 'meta', attrs: { name: 'twitter:image', content: image } },
	{ tag: 'meta', attrs: { name: 'twitter:image:alt', content: alt } },
];
