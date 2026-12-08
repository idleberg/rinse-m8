/// <reference types="bun" />

import { beforeEach, expect, test as it, mock } from 'bun:test';
import type { Episode } from './episodes';

function episode(id: string, date = '2026-01-01'): Episode {
	return { id, date, time: '12:00', mp3: `${id}.mp3` } as Episode;
}

const a = episode('a', '2026-01-03');
const b = episode('b', '2026-01-02');
const c = episode('c', '2026-01-01');

const calls: [string, unknown][] = [];
/** The command that rejects, if any. */
let failing = '';
/** What `read_export` returns. */
let file: object = {};

mock.module('@tauri-apps/api/core', () => ({
	convertFileSrc: String,
	invoke: async (command: string, args?: Record<string, unknown>) => {
		calls.push([command, args]);

		if (command === failing) {
			throw `${command} failed`;
		}

		if (command === 'read_export') {
			return file;
		}

		if (command === 'import_favourites') {
			return [...episodes.all, ...((args?.episodes ?? []) as Episode[])];
		}

		if (command === 'import_subscriptions') {
			return { ...settings.stored, subscriptions: args?.subscriptions };
		}

		if (command === 'get_custom_themes') {
			return {
				themes: [{ id: 'dusk', name: 'Dusk', extends: null, path: '/dusk.css' }],
				failures: [],
			};
		}
	},
}));

mock.module('@tauri-apps/plugin-dialog', () => ({
	open: async () => '/in.json',
	save: async () => '/out.json',
}));

const stored = new Map<string, unknown>([
	['loved', ['c', 'missing', 'a']],
	['seen', []],
]);

mock.module('@tauri-apps/plugin-store', () => ({
	load: async () => ({
		get: async (key: string) => stored.get(key),
		set: async (key: string, value: unknown) => {
			stored.set(key, value);
		},
	}),
}));

mock.module('@tauri-apps/api/event', () => ({
	listen: async () => {},
}));

mock.module('@tauri-apps/api/window', () => ({
	getCurrentWindow: () => ({ setTheme: async () => {} }),
}));

const local = new Map<string, string>();

globalThis.localStorage = {
	getItem: (key: string) => local.get(key) ?? null,
	setItem: (key: string, value: string) => {
		local.set(key, value);
	},
	removeItem: (key: string) => {
		local.delete(key);
	},
} as unknown as Storage;

globalThis.document = {
	documentElement: { dataset: {} },
	querySelector: () => null,
	createElement: () => ({}),
	body: { append: () => {} },
} as unknown as Document;

const { transfer } = await import('./transfer.svelte');
const { confirmation } = await import('./confirm.svelte');
const { episodes } = await import('./episodes.svelte');
const { errors } = await import('./errors.svelte');
const { player } = await import('./player.svelte');
const { settings } = await import('./settings.svelte');
const { theme } = await import('./theme.svelte');
const { appearance } = await import('./appearance.svelte');

episodes.replace([a, b, c]);
player.init();
await theme.load();

/** Lets the dialogs and the store settle. */
function settle() {
	return new Promise((resolve) => setTimeout(resolve));
}

/** Runs `action` and closes its dialog with the primary action, after `tick` changes its checkboxes. */
async function confirmWith(action: () => Promise<void>, tick?: (key: string) => boolean) {
	const running = action();

	await settle();

	for (const option of confirmation.question?.options ?? []) {
		option.checked = tick?.(option.key) ?? option.checked;
	}

	confirmation.answer('primary');
	await running;
}

beforeEach(async () => {
	await settle();
	calls.length = 0;
	failing = '';
	errors.clear();
});

it('lists the sections with something to export and writes the favourites in loved order and the settings', async () => {
	const exporting = transfer.exportFile();

	await settle();
	expect(
		confirmation.question?.options?.map(({ key, checked, disabled }) => [key, checked, disabled]),
	).toEqual([
		['subscriptions', false, true],
		['favourites', true, false],
		['settings', true, false],
	]);

	confirmation.answer('primary');
	await exporting;

	const [, args] = calls.find(([command]) => command === 'export_file') ?? [];
	const { sections } = args as {
		sections: { favourites: Episode[]; settings: Record<string, unknown> };
	};

	expect(sections.favourites.map((e) => e.id)).toEqual(['c', 'a']);
	expect(Object.keys(sections.settings).toSorted((x, y) => x.localeCompare(y))).toEqual([
		'appearance',
		'appUpdateInterval',
		'autoDownloads',
		'clearPlayer',
		'groupByShow',
		'imageStyle',
		'keepRunning',
		'playBehaviour',
		'seenAfter',
		'showOrder',
		'theme',
		'unseenBadge',
		'updateInterval',
	]);
	expect(sections.settings.appearance).toBeNull();
	expect(sections.settings.theme).toBe('graphix');
});

it("lists the file's sections with their counts and adds its favourites after the existing loves", async () => {
	const d = episode('d', '2025-12-31');

	file = { version: 1, favourites: [a, d] };

	const importing = transfer.importFile();

	await settle();
	expect(
		confirmation.question?.options?.map(({ label, checked, disabled }) => [
			label,
			checked,
			disabled,
		]),
	).toEqual([
		['Subscriptions (0)', false, true],
		['Favourites (2)', true, false],
		['Settings', false, true],
	]);

	confirmation.answer('primary');
	await importing;

	expect(errors.message).toBe('');
	expect(episodes.all.map((e) => e.id)).toContain('d');
	expect(player.lovedIds).toEqual(['c', 'missing', 'a', 'd']);
	expect(stored.get('loved')).toEqual(['c', 'missing', 'a', 'd']);
	expect(calls.map(([command]) => command)).not.toContain('love');
});

it('applies the settings at once, keeping the keys the file lacks and ignoring unknown ones', async () => {
	settings.stored.groupByShow = true;
	file = {
		version: 1,
		settings: {
			showOrder: 'alphabetical',
			theme: 'custom:dusk',
			appearance: 'dark',
			downloadFolder: '/elsewhere',
			unknown: 1,
		},
	};

	await confirmWith(transfer.importFile);

	expect(errors.message).toBe('');
	expect(calls).toContainEqual(['set_settings', { patch: { showOrder: 'alphabetical' } }]);
	expect(settings.stored.showOrder).toBe('alphabetical');
	expect(settings.stored.groupByShow).toBe(true);
	expect(theme.current).toBe('custom:dusk');
	expect(appearance.current).toBe('dark');
});

it('saves nothing from a settings section with a malformed value', async () => {
	file = {
		version: 1,
		settings: { showOrder: 'subscribed', theme: 'swizz', appearance: 'purple' },
	};
	await confirmWith(transfer.importFile);

	expect(errors.message).toContain('purple');
	expect(calls.map(([command]) => command)).not.toContain('set_settings');
	expect(settings.stored.showOrder).toBe('alphabetical');

	// An interval the menus don't offer, which would wrap `setInterval`'s delay round to 0
	file = { version: 1, settings: { showOrder: 'subscribed', appUpdateInterval: 600 } };
	await confirmWith(transfer.importFile);

	expect(errors.message).toContain('appUpdateInterval 600');
	expect(calls.map(([command]) => command)).not.toContain('set_settings');

	// One the backend rejects
	failing = 'set_settings';
	file = { version: 1, settings: { showOrder: 'sideways', theme: 'swizz', appearance: 'light' } };
	await confirmWith(transfer.importFile);

	expect(errors.message).toBe('set_settings failed');
	expect(settings.stored.showOrder).toBe('alphabetical');
	expect(theme.current).toBe('custom:dusk');
	expect(appearance.current).toBe('dark');
});

it("keeps the current theme when the file's custom theme isn't here", async () => {
	file = { version: 1, settings: { theme: 'custom:gone' } };
	await confirmWith(transfer.importFile);

	expect(errors.message).toBe('');
	expect(theme.current).toBe('custom:dusk');
});

it('applies settings, favourites and subscriptions in that order, keeping the ones applied before a failure', async () => {
	failing = 'import_subscriptions';
	file = {
		version: 1,
		subscriptions: [{ slug: 'x', title: 'X' }],
		favourites: [b],
		settings: { seenAfter: 4 },
	};
	await confirmWith(transfer.importFile);

	expect(
		calls
			.map(([command]) => command)
			.filter((command) => command.startsWith('import_') || command === 'set_settings'),
	).toEqual(['set_settings', 'import_favourites', 'import_subscriptions']);
	expect(errors.message).toBe('import_subscriptions failed');
	expect(settings.stored.seenAfter).toBe(4);
	expect(player.lovedIds).toContain('b');
	expect(transfer.importing).toBe(false);
});

it('imports only the ticked sections', async () => {
	file = { version: 1, favourites: [b], settings: { seenAfter: 8 } };
	await confirmWith(transfer.importFile, (key) => key === 'settings');

	expect(calls.map(([command]) => command)).not.toContain('import_favourites');
	expect(settings.stored.seenAfter).toBe(8);
});
