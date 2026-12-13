/// <reference types="bun" />

import { expect, test as it, mock } from 'bun:test';

mock.module('@tauri-apps/api/core', () => ({
	convertFileSrc: String,
	invoke: async (command: string, args?: { handle: string; password: string }) => {
		if (command === 'get_bluesky') {
			return null;
		}

		if (command === 'connect_bluesky') {
			if (args?.password !== 'right') {
				throw 'Invalid identifier or password';
			}

			return 'dj.bsky.social';
		}
	},
}));

let sendDisconnected = () => {};

mock.module('@tauri-apps/api/event', () => ({
	listen: async (event: string, handler: () => void) => {
		if (event === 'bluesky-disconnected') {
			sendDisconnected = handler;
		}
	},
}));

const { bluesky } = await import('./bluesky.svelte');
const { confirmation } = await import('./confirm.svelte');
const { errors } = await import('./errors.svelte');

bluesky.init();

it('stays disconnected and shows the error when the details are wrong', async () => {
	await bluesky.connect('@dj.bsky.social', 'wrong');
	expect(bluesky.handle).toBeNull();
	expect(errors.message).toBe('Invalid identifier or password');
	expect(bluesky.connecting).toBe(false);
});

it('connects as the handle Bluesky knows', async () => {
	const connected = bluesky.connect('@dj.bsky.social', 'right');

	expect(bluesky.connecting).toBe(true);
	await connected;
	expect(bluesky.handle).toBe('dj.bsky.social');
	expect(errors.message).toBe('');
	expect(bluesky.connecting).toBe(false);
});

it('disconnects once confirmed', async () => {
	const disconnected = bluesky.disconnect();

	expect(confirmation.question?.message).toBe('Disconnect @dj.bsky.social from Bluesky?');
	confirmation.answer('primary');
	await disconnected;
	expect(bluesky.handle).toBeNull();
});

it('disconnects when Bluesky rejects the login', async () => {
	await bluesky.connect('@dj.bsky.social', 'right');
	sendDisconnected();
	expect(bluesky.handle).toBeNull();
});
