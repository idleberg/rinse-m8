import { NucleoMatcher } from 'nucleo-matcher-wasm';
import { type Episode, formatDate, type Show } from './episodes';

/** One thing the palette can find. `key` stays the same across restarts, so a recent or learned pick can point to it;
 * `text` is what's matched and shown. */
export interface PaletteEntry {
	key: string;
	text: string;
}

/** An entry that does something when picked. */
export interface PaletteCommand extends PaletteEntry {
	run: () => unknown;
}

export interface PaletteResult<Entry extends PaletteEntry> {
	entry: Entry;
	/** The positions of the matched characters in `entry.text`, counted in code points. */
	marks: number[];
	/** Whether the entry is listed for being picked recently, above the rest. */
	recent: boolean;
}

/** How many recent picks are kept. */
const remembered = 10;

/** The keys of the entries picked last, newest first, each once. */
const recentKey = 'palette-recent';

/** What was typed, normalized, and the key of the entry last picked for it. */
const learnedKey = 'palette-learned';

/** At most this many results are shown, so the list stays short and marking them stays cheap. */
const shown = 50;

/** How a learned pick stores what was typed. */
const normalized = (input: string) => input.trim().toLowerCase();

/** The palette's entries, matched by fuzzy search on their text alone. */
export class Palette<Entry extends PaletteEntry> {
	#entries: Entry[] = [];

	/** Every entry's text, matched through the indexed API, so no strings cross back from WebAssembly. */
	readonly #matcher = new NucleoMatcher([]);

	// ponytail: the indexed API returns no character positions, so the shown results are matched a second time for them.
	// Drop this once it does.
	readonly #marker = new NucleoMatcher([]);

	#recent: string[] = JSON.parse(localStorage.getItem(recentKey) ?? '[]');
	readonly #learned: Record<string, string> = JSON.parse(localStorage.getItem(learnedKey) ?? '{}');

	constructor(entries: Entry[]) {
		this.entries = entries;
	}

	/** Replaces what's offered, e.g. as entries come and go with the player's state. The same array again is skipped,
	 * so it can be set before every search. */
	set entries(entries: Entry[]) {
		if (entries === this.#entries) {
			return;
		}

		this.#entries = entries;
		this.#matcher.setItems(entries.map((entry) => entry.text));
	}

	/** The entries matching `input`, best first, the one last picked for the same input before the rest. Without a
	 * pattern, every entry, the recent picks first. */
	search(input: string): PaletteResult<Entry>[] {
		const pattern = input.trim();
		let found = this.#entries;
		let recent: Entry[] = [];

		if (pattern) {
			const { indices } = this.#matcher.matchPatternIndexed(pattern) as { indices: Uint32Array };

			found = [...indices].map((index) => this.#entries[index] as Entry);

			const learned = found.find((entry) => entry.key === this.#learned[normalized(input)]);

			if (learned) {
				found = [learned, ...found.filter((entry) => entry !== learned)];
			}
		} else {
			// An entry no longer offered drops out of the recent picks
			recent = this.#recent.flatMap((key) => found.filter((entry) => entry.key === key));
			found = [...recent, ...found.filter((entry) => !recent.includes(entry))];
		}

		return found.slice(0, shown).map((entry) => ({
			entry,
			marks: this.#marks(pattern, entry.text),
			recent: recent.includes(entry),
		}));
	}

	/** Remembers that `entry` was picked for `input`. */
	pick(input: string, entry: Entry) {
		const typed = normalized(input);

		if (typed) {
			this.#learned[typed] = entry.key;
			localStorage.setItem(learnedKey, JSON.stringify(this.#learned));
		}

		this.#recent = [entry.key, ...this.#recent.filter((key) => key !== entry.key)].slice(
			0,
			remembered,
		);
		localStorage.setItem(recentKey, JSON.stringify(this.#recent));
	}

	#marks(pattern: string, text: string): number[] {
		if (!pattern) {
			return [];
		}

		this.#marker.setItems([text]);

		const [match] = this.#marker.matchPatternIndices(pattern) as [string, number, number[]][];

		return match?.[2] ?? [];
	}
}

/** A setting's values with their labels, in the order its control lists them. */
export type Options<Value> = readonly (readonly [Value, string])[];

/** The values of a checkbox setting. */
export const onOff: Options<boolean> = [
	[true, 'On'],
	[false, 'Off'],
];

/** A `Settings:` entry for each of the `name` setting's `options` but the `current` one, which hands its value to
 * `pick`. */
export function settingEntries<Value>(
	name: string,
	options: Options<Value>,
	current: Value,
	pick: (value: Value) => unknown,
): PaletteCommand[] {
	return options
		.filter(([value]) => value !== current)
		.map(([value, label]) => ({
			key: `settings:${name}:${value}`,
			text: `Settings: ${name}: ${label}`,
			run: () => pick(value),
		}));
}

/** A `Show:` entry for each show in `shows`, each slug once, that opens the show. */
export function showEntries(shows: Show[], open: (slug: string) => unknown): PaletteCommand[] {
	const bySlug = new Map(shows.map((show) => [show.slug, show]));

	return [...bySlug.values()].map(({ slug, title }) => ({
		key: `show:${slug}`,
		text: `Show: ${title}`,
		run: () => open(slug),
	}));
}

/** A `Play:` entry for each episode in `list` that's downloaded, by the ids in `downloaded`, or of a show in
 * `subscribed`, by slug, with its mp3 found at the last check. Other shows' episodes would drown the rest. Picking it
 * hands the episode to `play`. */
export function playEntries(
	list: Episode[],
	downloaded: string[],
	subscribed: string[],
	play: (episode: Episode) => unknown,
): PaletteCommand[] {
	const files = new Set(downloaded);
	const shows = new Set(subscribed);

	return list
		.filter(
			(episode) =>
				files.has(episode.id) || (shows.has(episode.showSlug) && episode.mp3Found === true),
		)
		.map((episode) => ({
			key: `play:${episode.id}`,
			text: `Play: ${[episode.showTitle, episode.displayTitle, formatDate(episode.date)].filter(Boolean).join(' · ')}`,
			run: () => play(episode),
		}));
}
