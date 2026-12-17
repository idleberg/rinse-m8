const HEX_BYTES = /^(?:[0-9a-f]{2})+$/u;
const BASE64URL = /^[\w-]+$/u;
const WHOLE_SECONDS = /^\d+$/u;

/**
 * The text a share link's hash or path encodes: unpadded base64url after `/v1/`, or Base16 without a version, as every
 * link shared before `/v1/` has it. Decoded by hand and with `atob`, since `Uint8Array.fromHex` and `fromBase64` are too
 * new for some browsers.
 * @param {string} hash `location.hash` with its `#`, or `location.pathname` with its `/`
 * @returns {string | null} null when empty, or when it's neither `/v1/` and unpadded base64url nor lowercase hex bytes
 */
function decode(hash) {
	let bytes;

	if (hash.startsWith('/v1/')) {
		const encoded = hash.slice('/v1/'.length);

		if (!BASE64URL.test(encoded)) {
			return null;
		}

		try {
			bytes = Uint8Array.from(
				atob(encoded.replaceAll('-', '+').replaceAll('_', '/')),
				(character) => character.charCodeAt(0),
			);
		} catch {
			// A length no base64 has
			return null;
		}
	} else {
		const encoded = hash.slice(1);

		if (!HEX_BYTES.test(encoded)) {
			return null;
		}

		bytes = new Uint8Array(encoded.length / 2);

		for (let i = 0; i < bytes.length; i += 1) {
			bytes[i] = Number.parseInt(encoded.slice(i * 2, i * 2 + 2), 16);
		}
	}

	return new TextDecoder().decode(bytes);
}

/**
 * What a share link stands for, from its hash or path. Text decoding to `shows/…` is a legacy path, forwarded as
 * it is. Anything else is search params: `s` and `e` name the show slug and episode id, `n` the show's name, `p` the
 * episode's slug on rinse.fm, `r` its station, and a whole-seconds `t` is kept.
 * @param {string} hash `location.hash` with its `#`, or `location.pathname` with its `/`
 * @returns {{ link: string, name: string | null, tune: boolean, listen: { href: string, label: string } | null } | null}
 * the `m8://` link, the show's name for the tab title, whether the link carries a time, and where to listen on rinse.fm
 * under what name, which a legacy path doesn't say; null for a hash that doesn't decode, or search params without `s`
 * or `e`
 */
export function readShare(hash) {
	const text = decode(hash);

	if (text === null) {
		return null;
	}

	if (text.startsWith('shows/')) {
		return { link: `m8://${text}`, name: null, tune: false, listen: null };
	}

	const params = new URLSearchParams(text);
	const slug = params.get('s');
	const id = params.get('e');
	const seconds = params.get('t');

	if (!(slug && id)) {
		return null;
	}

	const tune = seconds !== null && WHOLE_SECONDS.test(seconds);
	const link = `m8://shows/${encodeURIComponent(slug)}/${encodeURIComponent(id)}${tune ? `?t=${seconds}` : ''}`;

	const page = params.get('p');

	// The pages webPage in episodes.ts opens, URL-encoded since the link comes from anyone
	const listen = {
		href: page
			? `https://www.rinse.fm/episodes/${encodeURIComponent(page)}`
			: `https://www.rinse.fm/shows/${encodeURIComponent(slug)}`,
		label: params.get('r') || 'rinse.fm',
	};

	return { link, name: params.get('n') || null, tune, listen };
}
