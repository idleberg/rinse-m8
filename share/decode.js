const HEX_BYTES = /^(?:[0-9a-f]{2})+$/u;

/**
 * The `m8://` link a share page hash stands for: the hash is the Base16 of the link's path. Decoded by
 * hand, since `Uint8Array.fromHex` is too new for some browsers.
 * @param {string} hash `location.hash`, with its `#`
 * @returns {string | null} null without a hash, or with one that isn't lowercase hex bytes
 */
export function shareLink(hash) {
	const hex = hash.slice(1);

	if (!HEX_BYTES.test(hex)) {
		return null;
	}

	const bytes = new Uint8Array(hex.length / 2);

	for (let i = 0; i < bytes.length; i += 1) {
		bytes[i] = Number.parseInt(hex.slice(i * 2, i * 2 + 2), 16);
	}

	return `m8://${new TextDecoder().decode(bytes)}`;
}
