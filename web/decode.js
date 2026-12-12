const HEX_BYTES = /^(?:[0-9a-f]{2})+$/u;
const WHOLE_SECONDS = /^\d+$/u;

/**
 * The text a share link's hash or path encodes as Base16. Decoded by hand, since `Uint8Array.fromHex` is too new for
 * some browsers.
 * @param {string} hash `location.hash` with its `#`, or `location.pathname` with its `/`
 * @returns {string | null} null when empty, or when it isn't lowercase hex bytes
 */
function decode(hash) {
	const hex = hash.slice(1);

	if (!HEX_BYTES.test(hex)) {
		return null;
	}

	const bytes = new Uint8Array(hex.length / 2);

	for (let i = 0; i < bytes.length; i += 1) {
		bytes[i] = Number.parseInt(hex.slice(i * 2, i * 2 + 2), 16);
	}

	return new TextDecoder().decode(bytes);
}

/**
 * What a share link's hex stands for, from its hash or path. Hex decoding to `shows/…` is a legacy path, forwarded as
 * it is. Anything else is search params: `s` and `e` name the show slug and episode id, `n` the show's name, and a
 * whole-seconds `t` is kept.
 * @param {string} hash `location.hash` with its `#`, or `location.pathname` with its `/`
 * @returns {{ link: string, name: string | null, tune: boolean } | null} the `m8://` link, the show's name for the tab
 * title, and whether the link carries a time; null for a hash that doesn't decode, or search params without `s` or `e`
 */
export function readShare(hash) {
	const text = decode(hash);

	if (text === null) {
		return null;
	}

	if (text.startsWith('shows/')) {
		return { link: `m8://${text}`, name: null, tune: false };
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

	return { link, name: params.get('n') || null, tune };
}
