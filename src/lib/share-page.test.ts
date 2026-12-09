/// <reference types="bun" />

import { expect, test as it } from 'bun:test';
import { shareLink } from '../../share/decode.js';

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
	// javascript:alert(1)
	expect(shareLink('#6a6176617363726970743a616c657274283129')).toBe('m8://javascript:alert(1)');
});
