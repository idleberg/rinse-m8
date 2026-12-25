import { readFileSync } from 'node:fs';
import { readShare } from '../../web/decode.js';

// Relative to the working directory, which is the repo root locally and the function's root on Netlify, where
// included_files keeps the path
const page = readFileSync('web/index.html', 'utf8');

const ENTITIES: Record<string, string> = {
	'&': '&amp;',
	'<': '&lt;',
	'>': '&gt;',
	'"': '&quot;',
	"'": '&#39;',
};

/** Sets the content of the page's `og:<property>` tag, HTML-escaped. */
function setTag(html: string, property: string, value: string): string {
	const escaped = value.replace(/[&<>"']/gu, (character) => ENTITIES[character]);

	// A function replacement, so a `$` in the value stays as it is
	return html.replace(
		new RegExp(`(property="og:${property}"\\s+content=")[^"]*`, 'u'),
		(_, start) => start + escaped,
	);
}

/** The share page, with its preview tags naming the show the link carries. Fetches nothing: it all comes from the link. */
export default (request: Request): Response => {
	const { origin, pathname } = new URL(request.url);
	const share = readShare(pathname);
	let html = page;

	if (share?.name) {
		html = setTag(html, 'title', `${share.name} | Rinse M8`);
		html = setTag(html, 'url', origin + pathname);

		if (share.tune) {
			html = setTag(html, 'description', "Your mate's found a tune in this show you need to hear.");
		}
	}

	// The page depends only on its URL, so a link that's shared often runs the function about once. A deploy clears the
	// cache.
	return new Response(html, {
		headers: {
			'Content-Type': 'text/html; charset=utf-8',
			'Netlify-CDN-Cache-Control': 'public, durable, max-age=31536000',
		},
	});
};

// A hex path, as links shared before /v1/ have it, or base64url after /v1/. Static files such as decode.js keep priority,
// and their dots and folders don't match anyway.
export const config = {
	path: ['/:share([0-9a-f]+)', '/v1/:share([A-Za-z0-9_\\-]+)'],
	preferStatic: true,
};
