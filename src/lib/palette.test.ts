/// <reference types="bun" />

import { beforeEach, describe, expect, test as it } from 'bun:test';
import type { Episode } from './episodes';
import {
	onOff,
	Palette,
	type PaletteEntry,
	playEntries,
	settingEntries,
	showEntries,
} from './palette';

const local = new Map<string, string>();

globalThis.localStorage = {
	getItem: (key: string) => local.get(key) ?? null,
	setItem: (key: string, value: string) => {
		local.set(key, value);
	},
} as unknown as Storage;

beforeEach(() => local.clear());

const entries: PaletteEntry[] = ['My Shows', 'Player', 'Schedule', 'Shows', 'Downloads'].map(
	(label) => ({ key: `tab:${label}`, text: `Tab: ${label}` }),
);

const texts = (palette: Palette<PaletteEntry>, input: string) =>
	palette.search(input).map((result) => result.entry.text);

describe('matching', () => {
	it('finds entries by their text', () => {
		expect(texts(new Palette(entries), 'down')).toEqual(['Tab: Downloads']);
		expect(new Set(texts(new Palette(entries), 'shows'))).toEqual(
			new Set(['Tab: My Shows', 'Tab: Shows']),
		);
	});

	it('marks the matched characters, counted in code points', () => {
		const [result] = new Palette(entries).search('plyr');
		const characters = Array.from(result?.entry.text ?? '');

		expect(result?.entry.text).toBe('Tab: Player');
		expect(result?.marks.map((position) => characters[position]).join('')).toBe('Plyr');
	});

	it('lists every entry in order without a pattern, none marked', () => {
		const results = new Palette(entries).search('  ');

		expect(results.map((result) => result.entry)).toEqual(entries);
		expect(results.every((result) => result.marks.length === 0 && !result.recent)).toBe(true);
	});
});

describe('recent picks', () => {
	it('come first without a pattern, newest first, each once, then the rest', () => {
		const palette = new Palette(entries);

		for (const text of ['Tab: Shows', 'Tab: Player', 'Tab: Shows']) {
			palette.pick('', entries.find((entry) => entry.text === text) as PaletteEntry);
		}

		const results = palette.search('');

		expect(results.map((result) => result.entry.text)).toEqual([
			'Tab: Shows',
			'Tab: Player',
			'Tab: My Shows',
			'Tab: Schedule',
			'Tab: Downloads',
		]);
		expect(results.map((result) => result.recent)).toEqual([true, true, false, false, false]);
	});

	it('keep the last ten, after a restart too', () => {
		const many = Array.from({ length: 12 }, (_, i) => ({ key: `e${i}`, text: `Entry ${i}` }));
		const palette = new Palette(many);

		for (const entry of many) {
			palette.pick('', entry);
		}

		const recent = new Palette(many).search('').filter((result) => result.recent);

		expect(recent.map((result) => result.entry.key)).toEqual([
			'e11',
			'e10',
			'e9',
			'e8',
			'e7',
			'e6',
			'e5',
			'e4',
			'e3',
			'e2',
		]);
	});

	it('drop out once their entry is gone, and are left out with a pattern', () => {
		new Palette(entries).pick('', { key: 'tab:Gone', text: 'Tab: Gone' });
		new Palette(entries).pick('', entries[1] as PaletteEntry);

		const palette = new Palette(entries);

		expect(palette.search('').filter((result) => result.recent)).toHaveLength(1);
		expect(palette.search('play').some((result) => result.recent)).toBe(false);
	});
});

describe('learned picks', () => {
	it('rank the entry last picked for the same input first, after a restart too', () => {
		const palette = new Palette(entries);
		const last = palette.search('s').at(-1)?.entry as PaletteEntry;

		expect(palette.search('s')[0]?.entry).not.toBe(last);

		palette.pick(' S ', last);

		expect(palette.search('s')[0]?.entry).toBe(last);
		expect(new Palette(entries).search('S  ')[0]?.entry).toBe(last);
	});

	it('only count for the same input', () => {
		const palette = new Palette(entries);
		const downloads = entries[4] as PaletteEntry;

		palette.pick('do', downloads);

		expect(palette.search('s')[0]?.entry).not.toBe(downloads);
	});

	it('follow the latest pick for an input', () => {
		const palette = new Palette(entries);

		palette.pick('s', entries[2] as PaletteEntry);
		palette.pick('s', entries[3] as PaletteEntry);

		expect(new Palette(entries).search('s')[0]?.entry).toBe(entries[3]);
	});
});

describe('changing entries', () => {
	it('matches the new entries once they are set', () => {
		const palette = new Palette(entries);

		palette.entries = [{ key: 'player:Pause', text: 'Player: Pause' }];

		expect(texts(palette, 'pause')).toEqual(['Player: Pause']);
		expect(texts(palette, 'down')).toEqual([]);
	});
});

describe('show entries', () => {
	it('list each show once across the directory and the subscriptions, and open it', () => {
		const opened: string[] = [];
		const shows = showEntries(
			[
				{ slug: 'hessle', title: 'Hessle Audio' },
				{ slug: 'swamp81', title: 'Swamp 81' },
				{ slug: 'hessle', title: 'Hessle Audio' },
				{ slug: 'subscribed-only', title: 'Subscribed Only' },
			],
			(slug) => opened.push(slug),
		);

		expect(shows.map((entry) => entry.text)).toEqual([
			'Show: Hessle Audio',
			'Show: Swamp 81',
			'Show: Subscribed Only',
		]);

		shows[2]?.run();

		expect(opened).toEqual(['subscribed-only']);
	});
});

const episode = (id: string, fields: Partial<Episode>): Episode => ({
	id,
	slug: null,
	title: '',
	showId: '',
	showSlug: 'hessle',
	showTitle: 'Hessle Audio',
	displayTitle: null,
	station: 'Rinse FM',
	date: '2026-11-02',
	time: '12:00',
	length: 120,
	rebroadcast: false,
	genres: [],
	mp3: 'https://example.com/a.mp3',
	scheduled: false,
	mp3Found: true,
	image: null,
	showImage: null,
	...fields,
});

describe('play entries', () => {
	it('list downloaded episodes and subscribed ones whose mp3 was found, and hand the episode to play', () => {
		const found = episode('found', { displayTitle: 'Pangaea' });
		const downloaded = episode('downloaded', {
			showSlug: 'swamp81',
			showTitle: 'Swamp 81',
			mp3Found: false,
			date: '2026-11-09',
		});
		const played: Episode[] = [];
		const plays = playEntries(
			[
				found,
				downloaded,
				episode('missing', { mp3Found: false }),
				episode('unchecked', { mp3Found: null }),
				episode('unsubscribed', { showSlug: 'swamp81', showTitle: 'Swamp 81' }),
			],
			['downloaded'],
			['hessle'],
			(chosen) => played.push(chosen),
		);

		expect(plays.map((entry) => entry.text)).toEqual([
			'Play: Hessle Audio · Pangaea · 2026/11/02',
			'Play: Swamp 81 · 2026/11/09',
		]);

		plays[1]?.run();

		expect(played).toEqual([downloaded]);
	});
});

it('narrows to one episode by part of its show title and its date', () => {
	const palette = new Palette([
		...showEntries([{ slug: 'hessle', title: 'Hessle Audio' }], Boolean),
		...playEntries(
			['2026-11-02', '2026-11-09', '2026-12-01'].map((date) => episode(date, { date })),
			[],
			['hessle'],
			Boolean,
		),
	]);

	expect(texts(palette, 'hessle 2026/11/09')).toEqual(['Play: Hessle Audio · 2026/11/09']);
});

describe('setting entries', () => {
	it('list each value but the current one, labelled, and hand the value to pick', () => {
		const picked: (string | undefined)[] = [];
		const appearance = settingEntries(
			'Appearance',
			[
				['light', 'Light'],
				[undefined, 'System'],
				['dark', 'Dark'],
			],
			'dark',
			(value) => picked.push(value),
		);

		expect(appearance.map((entry) => entry.text)).toEqual([
			'Settings: Appearance: Light',
			'Settings: Appearance: System',
		]);

		appearance[1]?.run();

		expect(picked).toEqual([undefined]);
	});

	it('offer on/off settings as On and Off, each value with its own key', () => {
		const on = settingEntries('Group by Show', onOff, false, Boolean);
		const off = settingEntries('Group by Show', onOff, true, Boolean);

		expect([...on, ...off].map(({ key, text }) => [key, text])).toEqual([
			['settings:Group by Show:true', 'Settings: Group by Show: On'],
			['settings:Group by Show:false', 'Settings: Group by Show: Off'],
		]);
	});
});
