/// <reference types="bun" />

import { expect, test as it } from 'bun:test';
import preview, { config } from '../../netlify/functions/preview';

const hex = (text: string) =>
	Array.from(new TextEncoder().encode(text), (byte) => byte.toString(16).padStart(2, '0')).join('');

/** The page the function serves for a path, and the content of each `og:` tag in it. */
async function tags(path: string) {
	const response = await preview(new Request(`https://rinse-m8.idleberg.com${path}`));
	const html = await response.text();
	const content = (property: string) =>
		html.match(new RegExp(`property="og:${property}"\\s+content="([^"]*)"`, 'u'))?.[1];

	return {
		response,
		title: content('title'),
		url: content('url'),
		description: content('description'),
	};
}

it('titles the preview with the show name the link carries, points it at the link, and caches it at the CDN', async () => {
	const path = `/${hex('s=hessle-audio&e=123&n=Hessle+Audio')}`;
	const { response, title, url } = await tags(path);

	expect(title).toBe('Hessle Audio | Rinse M8');
	expect(url).toBe(`https://rinse-m8.idleberg.com${path}`);

	// The page depends only on its URL
	expect(response.headers.get('Netlify-CDN-Cache-Control')).toContain('durable');
});

it('HTML-escapes the show name', async () => {
	const { title } = await tags(
		`/${hex(`s=x&e=1&n=${encodeURIComponent('Tom & "Jerry" <b>\'s $& $1')}`)}`,
	);

	expect(title).toBe('Tom &amp; &quot;Jerry&quot; &lt;b&gt;&#39;s $&amp; $1 | Rinse M8');
});

it('describes a link with a valid time as a tune, as the page does', async () => {
	const tune = await tags(`/${hex('s=hessle-audio&e=123&n=Hessle+Audio&t=90')}`);
	const untimed = await tags(`/${hex('s=hessle-audio&e=123&n=Hessle+Audio&t=abc')}`);

	expect(tune.description).toBe('Your mate&#39;s found a tune in this show you need to hear.');
	expect(untimed.description).toBe(
		'A desktop app for listening back to Rinse FM, Kool FM and the rest of the family.',
	);
});

it('keeps the static tags for a legacy, undecodable or nameless link', async () => {
	const paths = [
		`/${hex('shows/hessle-audio/123')}`,
		'/7',
		`/${hex('n=Hessle+Audio')}`,
		`/${hex('s=hessle-audio&e=123')}`,
	];

	for (const { title, url, description } of await Promise.all(paths.map(tags))) {
		expect(title).toBe('Rinse M8');
		expect(url).toBe('https://rinse-m8.idleberg.com/');
		expect(description).toBe(
			'A desktop app for listening back to Rinse FM, Kool FM and the rest of the family.',
		);
	}
});

it('titles the preview of a base64url link the same as its hex link', async () => {
	// Unpadded base64url of `s=hessle-audio&e=123&n=Hessle+Audio`
	const { title } = await tags('/cz1oZXNzbGUtYXVkaW8mZT0xMjMmbj1IZXNzbGUrQXVkaW8');

	expect(title).toBe('Hessle Audio | Rinse M8');
});

it('runs for a hex or base64url path, and leaves the page’s files and the page itself to be served as they are', () => {
	const pattern = new URLPattern({ pathname: config.path });
	const runs = (path: string) => pattern.test(`https://rinse-m8.idleberg.com${path}`);

	for (const path of [
		`/${hex('s=hessle-audio&e=123')}`,
		'/cz1oZXNzbGUtYXVkaW8mZT0xMjMmbj1IZXNzbGUrQXVkaW8',
		'/cz1oZXNzbGUtYXVkaW8mZT0xMjMmbj0-Pz4mdD05MA',
		'/cz1oZXNzbGUtYXVkaW8mZT0xMjMmbj0_Pj8mdD05MA',
	]) {
		expect(runs(path)).toBe(true);
	}

	for (const path of [
		'/',
		'/decode.js',
		'/favicon.png',
		'/fonts/space-mono-latin-400-normal.woff2',
	]) {
		expect(runs(path)).toBe(false);
	}
});
