/// <reference types="bun" />

import { expect, test as it } from 'bun:test';
import { readShare } from '../../web/decode.js';

const shareLink = (hash: string) => readShare(hash)?.link ?? null;
const showName = (hash: string) => readShare(hash)?.name ?? null;

const hexHash = (text: string) =>
	`#${Array.from(new TextEncoder().encode(text), (byte) => byte.toString(16).padStart(2, '0')).join('')}`;

it('turns a hex hash into the m8:// link of its path', () => {
	expect(shareLink('#73686f77732f686573736c652d617564696f2f313233')).toBe(
		'm8://shows/hessle-audio/123',
	);
});

it('decodes the hex as UTF-8, keeping the path’s URL-encoding', () => {
	expect(shareLink('#73686f77732f63686c6f2543332541392d6361696c6c65742f31')).toBe(
		'm8://shows/chlo%C3%A9-caillet/1',
	);
});

it('has no link without a hash, or with one that isn’t lowercase hex bytes', () => {
	for (const hash of ['', '#', '#7', '#73z8', '#73686F', '#%73', '#7 3']) {
		expect(shareLink(hash)).toBeNull();
	}
});

it('keeps the m8:// scheme whatever the hash decodes to', () => {
	// javascript:alert(1), which is neither a legacy path nor search params with `s` and `e`
	expect(shareLink('#6a6176617363726970743a616c657274283129')).toBeNull();
	expect(shareLink(hexHash('s=javascript:alert(1)&e=../../x'))).toBe(
		'm8://shows/javascript%3Aalert(1)/..%2F..%2Fx',
	);
});

// Hex of `s=hessle-audio&e=123&n=Hessle+Audio`
const hessle = '#733d686573736c652d617564696f26653d313233266e3d486573736c652b417564696f';

it('turns a search-param hash into the m8:// link of its show slug and episode id', () => {
	expect(shareLink(hessle)).toBe('m8://shows/hessle-audio/123');
});

it('reads an unpadded base64url path after /v1/ the same as the hex of the same search params', () => {
	// Unpadded base64url of each text. Shared names never hold `>` or `?` unescaped, but here they make `-` and `_`.
	const links = {
		'cz1oZXNzbGUtYXVkaW8mZT0xMjMmbj0-Pz4mdD05MA': 's=hessle-audio&e=123&n=>?>&t=90',
		cz1oZXNzbGUtYXVkaW8mZT0xMjMmbj0_Pj8mdD05MA: 's=hessle-audio&e=123&n=?>?&t=90',
	};

	for (const [base64url, text] of Object.entries(links)) {
		expect(readShare(`/v1/${base64url}`)).toEqual(readShare(hexHash(text)));
	}

	expect(readShare('/v1/cz1oZXNzbGUtYXVkaW8mZT0xMjMmbj0-Pz4mdD05MA')).toEqual({
		link: 'm8://shows/hessle-audio/123?t=90',
		name: '>?>',
		tune: true,
		listen: { href: 'https://www.rinse.fm/shows/hessle-audio', label: 'rinse.fm' },
	});
});

it('has no link for base64url without /v1/, in a hash, or after an unknown version', () => {
	const base64url = 'cz1oZXNzbGUtYXVkaW8mZT0xMjMmbj0-Pz4mdD05MA';

	for (const hash of [
		`/${base64url}`,
		`#${base64url}`,
		`#v1/${base64url}`,
		`/v2/${base64url}`,
		`/v1/${base64url}/`,
	]) {
		expect(readShare(hash)).toBeNull();
	}
});

it('has no link for /v1/ followed by anything but unpadded base64url', () => {
	// `s=hessle-audio&e=123` padded, in base64 rather than base64url, cut to a length no base64 has, with a stray `.`,
	// and as hex
	for (const path of [
		'/v1/cz1oZXNzbGUtYXVkaW8mZT0xMjM=',
		'/v1/cz1oZXNzbGUtYXVkaW8mZT0xMjMmbj0+Pz4mdD05MA',
		'/v1/cz1oZXNzbGUtYXVkaW8mZT0xMjMmbj0/Pj8mdD05MA',
		'/v1/cz1oZXNzbGUtYXVkaW8mZT0xMjMmbj0-Pz4mdD05M',
		'/v1/cz1oZXNzbGUtYXVkaW8mZT0xMjM.',
		`/v1/${hessle.slice(1)}`,
		'/v1/',
	]) {
		expect(shareLink(path)).toBeNull();
	}
});

it('reads a path link the same as a hash link, and has no link for the page’s own path', () => {
	expect(shareLink(`/${hessle.slice(1)}`)).toBe('m8://shows/hessle-audio/123');

	// The page on Netlify and on GitHub Pages
	for (const path of ['/', '/rinse-m8/']) {
		expect(shareLink(path)).toBeNull();
	}
});

it('has no link for search params without a show slug or episode id', () => {
	for (const text of ['e=123&n=Hessle+Audio', 's=hessle-audio', 's=&e=123', 'n=Hessle+Audio']) {
		expect(shareLink(hexHash(text))).toBeNull();
	}
});

it('forwards whole, non-negative seconds as t, and drops any other t', () => {
	expect(shareLink(hexHash('s=hessle-audio&e=123&t=90'))).toBe('m8://shows/hessle-audio/123?t=90');
	expect(shareLink(hexHash('s=hessle-audio&e=123&t=0'))).toBe('m8://shows/hessle-audio/123?t=0');
	expect(readShare(hexHash('s=hessle-audio&e=123&t=90'))?.tune).toBe(true);
	expect(readShare(hexHash('s=hessle-audio&e=123&t=-1'))?.tune).toBe(false);
	expect(readShare(hexHash('shows/hessle-audio/123?t=90'))?.tune).toBe(false);

	for (const t of ['abc', '-1', '1.5', '', '90&x=1', ' 90']) {
		expect(shareLink(hexHash(`s=hessle-audio&e=123&t=${encodeURIComponent(t)}`))).toBe(
			'm8://shows/hessle-audio/123',
		);
	}
});

it('names the show from n as written, and has no name without one or for a legacy path', () => {
	expect(showName(hessle)).toBe('Hessle Audio');
	expect(showName(hexHash('s=x&e=1&n=Tom+%26+Jerry+%3Cb%3E+Chlo%C3%A9'))).toBe(
		'Tom & Jerry <b> Chloé',
	);
	expect(showName(hexHash('s=hessle-audio&e=123'))).toBeNull();
	expect(showName(hexHash('shows/hessle-audio/123?n=x'))).toBeNull();
	expect(showName('#zz')).toBeNull();
});

it("listens on the episode's page under its station's name, from p and r", () => {
	expect(
		readShare(hexHash('s=pariah&e=1&p=pariah-presents-voam-03-07-2025-2200&r=Kool+FM'))?.listen,
	).toEqual({
		href: 'https://www.rinse.fm/episodes/pariah-presents-voam-03-07-2025-2200',
		label: 'Kool FM',
	});
});

it("listens on the show's page without p, and calls it rinse.fm without r", () => {
	expect(readShare(hexHash('s=chlo%C3%A9/%25&e=1'))?.listen).toEqual({
		href: 'https://www.rinse.fm/shows/chlo%C3%A9%2F%25',
		label: 'rinse.fm',
	});
	expect(readShare(hexHash('s=pariah&e=1&p=a/b&r=Kool+FM'))?.listen?.href).toBe(
		'https://www.rinse.fm/episodes/a%2Fb',
	);
});

it('has nothing to listen on for a legacy path', () => {
	expect(readShare(hexHash('shows/hessle-audio/123'))?.listen).toBeNull();
});
