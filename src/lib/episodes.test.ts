/// <reference types="bun" />

import { expect, test as it } from 'bun:test';
import { readShare } from '../../web/decode.js';
import {
	available,
	dead,
	deadFav,
	defaultSort,
	type Episode,
	episodeLabel,
	favOptions,
	matchesFavFilters,
	matchesFilters,
	monthsAgo,
	mostPlayed,
	moveItem,
	newestPerShow,
	orderSections,
	passesCheckboxes,
	type ShowOrder,
	shareLink,
	sortEpisodes,
	sortShows,
	stationsOf,
	toggleSort,
	truncate,
	unwrap,
	webPage,
	weeksAgo,
} from './episodes';

const BASE64URL_PATH = /^\/v1\/[\w-]+$/u;

function episode(id: string, date: string, show: string): Episode {
	return {
		id,
		slug: null,
		title: id,
		showId: id,
		showSlug: id,
		showTitle: show,
		displayTitle: null,
		station: 'Rinse FM',
		date,
		time: '12:00',
		length: 60,
		rebroadcast: false,
		genres: [],
		mp3: null,
		scheduled: true,
		mp3Found: null,
		image: null,
		showImage: null,
	};
}

const episodes = [
	episode('a', '2026-10-01', 'Beta'),
	episode('b', '2026-10-03', 'Gamma'),
	episode('c', '2026-10-02', 'Alpha'),
];
const ids = (list: Episode[]) => list.map(({ id }) => id);

it("the web page is the episode's page, or its show's page for an episode without a slug", () => {
	const withSlug = { ...episode('a', '2026-10-01', 'Alpha'), slug: 'a-01-10-2026-1200' };

	expect(webPage(withSlug)).toBe('https://www.rinse.fm/episodes/a-01-10-2026-1200');
	expect(webPage(episode('a', '2026-10-01', 'Alpha'))).toBe('https://www.rinse.fm/shows/a');
});

// Decoded by the share page, then read back like share_link in lib.rs: the host, then the show slug and episode id as path segments
it("a share link is an https link to the share page, whose /v1/ base64url path decodes to the episode's m8:// link", () => {
	const url = new URL(
		shareLink(
			{
				...episode('a b/c%', '2026-10-01', 'Tom & Jerry + <b> Chloé'),
				showSlug: 'chloé/%',
			},
			[],
		),
	);

	expect(url.origin).toBe('https://rinse-m8.idleberg.com');
	expect(url.hash).toBe('');
	expect(url.pathname).toMatch(BASE64URL_PATH);
	expect(readShare(url.pathname)).toEqual({
		link: 'm8://shows/chlo%C3%A9%2F%25/a%20b%2Fc%25',
		name: 'Tom & Jerry + <b> Chloé',
		tune: false,
		listen: { href: 'https://www.rinse.fm/shows/chlo%C3%A9%2F%25', label: 'Rinse FM' },
	});
});

it('a share link path is /v1/ and the unpadded base64url of its show slug, episode id, show name and station as search params', () => {
	const url = new URL(
		shareLink({ ...episode('123', '2026-10-01', 'Hessle Audio'), showSlug: 'hessle-audio' }, []),
	);

	// s=hessle-audio&e=123&n=Hessle+Audio&r=Rinse+FM
	expect(url.pathname).toBe('/v1/cz1oZXNzbGUtYXVkaW8mZT0xMjMmbj1IZXNzbGUrQXVkaW8mcj1SaW5zZStGTQ');
});

it('a share link with seconds carries them as whole seconds in t', () => {
	const hessle = { ...episode('123', '2026-10-01', 'Hessle Audio'), showSlug: 'hessle-audio' };

	expect(readShare(new URL(shareLink(hessle, [], 90.7)).pathname)?.link).toBe(
		'm8://shows/hessle-audio/123?t=90',
	);
	expect(readShare(new URL(shareLink(hessle, [], 0)).pathname)?.link).toBe(
		'm8://shows/hessle-audio/123?t=0',
	);
});

// Rinse puts one mp3 on repeats, and the show endpoint lists none flagged as a rebroadcast
it('a flagged rebroadcast shares the earliest unflagged cached episode with its mp3, and keeps its t', () => {
	const mp3 = 'https://replay.rinse.fm/swu/Pinch051126.mp3';
	const pinch = (id: string, date: string, time: string, rebroadcast: boolean): Episode => ({
		...episode(id, date, 'Pinch'),
		showSlug: 'pinch',
		time,
		rebroadcast,
		mp3,
	});
	const rebroadcast = pinch('2319855', '2026-11-07', '01:00', true);
	const cache = [
		rebroadcast,
		pinch('2318770', '2026-11-05', '21:00', false),
		pinch('2318700', '2026-11-04', '19:00', true),
		pinch('2318769', '2026-11-05', '19:00', false),
		{
			...pinch('2310000', '2026-10-01', '19:00', false),
			mp3: 'https://replay.rinse.fm/swu/Other.mp3',
		},
	];

	expect(readShare(new URL(shareLink(rebroadcast, cache, 90)).pathname)?.link).toBe(
		'm8://shows/pinch/2318769?t=90',
	);
});

it('a rebroadcast without an mp3 or an unflagged cached episode with it shares its own id', () => {
	const rebroadcast = {
		...episode('2319855', '2026-11-07', 'Pinch'),
		showSlug: 'pinch',
		rebroadcast: true,
	};
	const original = { ...episode('2318769', '2026-11-05', 'Pinch'), showSlug: 'pinch' };
	const link = (shared: Episode, cache: Episode[]) =>
		readShare(new URL(shareLink(shared, cache)).pathname)?.link;

	expect(link(rebroadcast, [rebroadcast, original])).toBe('m8://shows/pinch/2319855');
	expect(link({ ...rebroadcast, mp3: 'x.mp3' }, [{ ...original, mp3: 'y.mp3' }])).toBe(
		'm8://shows/pinch/2319855',
	);
});

it("a share link listens on the episode's page under its station's name, and leaves out what the episode lacks", () => {
	const pariah = {
		...episode('1', '2026-10-01', 'Pariah'),
		showSlug: 'pariah',
		slug: 'pariah-presents-voam-03-07-2025-2200',
		station: 'Kool FM',
	};
	const listen = (shared: Episode) => readShare(new URL(shareLink(shared, [])).pathname)?.listen;

	expect(listen(pariah)).toEqual({
		href: 'https://www.rinse.fm/episodes/pariah-presents-voam-03-07-2025-2200',
		label: 'Kool FM',
	});
	expect(listen({ ...pariah, slug: null, station: 'drumsheds-room-y' })).toEqual({
		href: 'https://www.rinse.fm/shows/pariah',
		label: 'rinse.fm',
	});
});

it('a flagged rebroadcast listens on its original’s page', () => {
	const mp3 = 'https://replay.rinse.fm/swu/Pinch051126.mp3';
	const pinch = { ...episode('2319855', '2026-11-07', 'Pinch'), showSlug: 'pinch', mp3 };
	const rebroadcast = { ...pinch, slug: 'pinch-07-11-2026-0100', rebroadcast: true };
	const original = { ...pinch, id: '2318769', date: '2026-11-05', slug: 'pinch-05-11-2026-1900' };

	expect(
		readShare(new URL(shareLink(rebroadcast, [rebroadcast, original])).pathname)?.listen?.href,
	).toBe('https://www.rinse.fm/episodes/pinch-05-11-2026-1900');
});

it('the default order is newest first', () => {
	expect(ids(sortEpisodes(episodes, defaultSort))).toEqual(['b', 'c', 'a']);
});

it('sorting by a column ascends, and sorting by it again reverses', () => {
	const ascending = toggleSort(defaultSort, 'show');

	expect(ids(sortEpisodes(episodes, ascending))).toEqual(['c', 'a', 'b']);
	expect(ids(sortEpisodes(episodes, toggleSort(ascending, 'show')))).toEqual(['b', 'a', 'c']);
});

it('sorts plays numerically, and an episode never played counts as 0', () => {
	const plays = { a: 10, b: 9 };

	expect(ids(sortEpisodes(episodes, mostPlayed, plays))).toEqual(['a', 'b', 'c']);
	expect(ids(sortEpisodes(episodes, toggleSort(mostPlayed, 'plays'), plays))).toEqual([
		'c',
		'b',
		'a',
	]);
});

it('an episode is available unless it has no mp3 or its last check got a 404', () => {
	const mp3 = { ...episode('a', '2026-10-01', 'Beta'), mp3: 'https://replay.rinse.fm/uk/a.mp3' };

	expect(available(mp3)).toBe(true);
	expect(available({ ...mp3, mp3Found: true })).toBe(true);
	expect(available({ ...mp3, mp3Found: false })).toBe(false);
	expect(available(episode('a', '2026-10-01', 'Beta'))).toBe(false);
});

it('a missing episode is dead once it is over a month old', () => {
	const missing = {
		...episode('a', '2026-10-01', 'Beta'),
		mp3: 'https://replay.rinse.fm/uk/a.mp3',
		mp3Found: false,
	};
	const noon = (date: string) => new Date(`${date}T12:00:00Z`);

	expect(dead(missing, noon('2026-10-31'))).toBe(false);
	expect(dead(missing, noon('2026-11-01'))).toBe(true);
	expect(dead({ ...missing, mp3Found: null }, noon('2026-12-01'))).toBe(false);
});

it('a favourite is dead when its mp3 got a 404 and it has no download, whatever its age', () => {
	const missing = { ...episode('a', '2099-01-01', 'Beta'), mp3Found: false };

	expect(deadFav(missing)).toBe(true);
	expect(deadFav(missing, '/downloads/a.mp3')).toBe(false);
	expect(deadFav({ ...missing, mp3Found: null })).toBe(false);
});

it('moving an item to an index reorders the list, and an out-of-range index changes nothing', () => {
	const list = ['a', 'b', 'c'];

	expect(moveItem(list, 2, 0)).toEqual(['c', 'a', 'b']);
	expect(moveItem(list, 0, 2)).toEqual(['b', 'c', 'a']);
	expect(moveItem(list, 3, 0)).toEqual(list);
	expect(moveItem(list, -1, 0)).toEqual(list);
	expect(moveItem(list, 0, 3)).toEqual(list);
	expect(list).toEqual(['a', 'b', 'c']);
});

it('the label reads show, then subtitle if there is one, then date', () => {
	const plain = episode('a', '2026-10-01', 'Beta');

	expect(episodeLabel(plain)).toBe('Beta – 2026/10/01');
	expect(episodeLabel({ ...plain, displayTitle: 'Guest Mix' })).toBe(
		'Beta – Guest Mix – 2026/10/01',
	);
});

it('sorting shows by last aired starts freshest first, and undated shows stay last either way', () => {
	const show = (slug: string) => ({ slug, title: slug, station: '', genres: [] });
	const shows = [show('undated'), show('old'), show('new'), show('also-undated'), show('also-old')];
	const lastAired = { old: '2026-01-01', new: '2026-05-01', 'also-old': '2026-01-01' };
	const freshest = toggleSort(null, 'lastAired', false);

	expect(sortShows(shows, freshest, lastAired).map((s) => s.slug)).toEqual([
		'new',
		'old',
		'also-old',
		'undated',
		'also-undated',
	]);
	expect(sortShows(shows, toggleSort(freshest, 'lastAired'), lastAired).map((s) => s.slug)).toEqual(
		['old', 'also-old', 'new', 'undated', 'also-undated'],
	);
	expect(sortShows(shows, null, lastAired)).toEqual(shows);
});

it('orders sections by subscription, A–Z by title ignoring case, or newest shown episode first', () => {
	const sections = [
		{ show: { slug: 'b', title: 'beta' }, episodes: [episode('b1', '2026-01-01', 'beta')] },
		{ show: { slug: 'c', title: 'Charlie' }, episodes: [] },
		{
			show: { slug: 'a', title: 'Alpha' },
			episodes: [
				episode('a2', '2025-12-01', 'Alpha'),
				{ ...episode('a1', '2026-01-01', 'Alpha'), time: '13:00' },
			],
		},
	];
	const slugs = (order: ShowOrder) => orderSections(sections, order).map((s) => s.show.slug);

	expect(slugs('subscribed')).toEqual(['b', 'c', 'a']);
	expect(slugs('alphabetical')).toEqual(['a', 'b', 'c']);
	expect(slugs('lastUpdated')).toEqual(['a', 'b', 'c']);
});

it('months ago lands on the same day, or the last day of a shorter month', () => {
	expect(monthsAgo(24, new Date('2026-11-03T12:00:00Z'))).toBe('2024-11-03');
	expect(monthsAgo(6, new Date('2026-08-31T12:00:00Z'))).toBe('2026-02-28');
	expect(monthsAgo(12, new Date('2026-01-15T12:00:00Z'))).toBe('2025-01-15');
});

it('weeks ago counts back from the London date, across a month boundary', () => {
	// 23:30 UTC is already 2 October in London (BST)
	expect(weeksAgo(1, new Date('2026-10-01T23:30:00Z'))).toBe('2026-09-25');
	expect(weeksAgo(12, new Date('2026-03-10T12:00:00Z'))).toBe('2025-12-16');
});

it('a station passes only while its checkbox is ticked, and a station without one always does', () => {
	const filters = { shownStations: ['Kool FM'], search: '' };

	expect(matchesFilters('Kool FM', ['A'], filters)).toBe(true);
	expect(matchesFilters('Rinse FM', ['A'], filters)).toBe(false);
	expect(matchesFilters('', ['A'], filters)).toBe(true);
});

it('the search matches any text, ignoring case and surrounding spaces', () => {
	const filters = { shownStations: ['Rinse FM'], search: '  GRIME ' };

	expect(matchesFilters('Rinse FM', ['Show', 'grime'], filters)).toBe(true);
	expect(matchesFilters('Rinse FM', ['Show', 'garage'], filters)).toBe(false);
});

it('the checkboxes hide episodes without a download, and rebroadcasts', () => {
	const withMp3 = { ...episode('a', '2026-10-01', 'A'), mp3: 'a.mp3' };
	const rebroadcast = { ...withMp3, rebroadcast: true };

	expect(passesCheckboxes(withMp3, { mp3Only: true, hideRebroadcasts: true })).toBe(true);
	expect(
		passesCheckboxes(episode('b', '2026-10-01', 'B'), { mp3Only: true, hideRebroadcasts: false }),
	).toBe(false);
	expect(passesCheckboxes(rebroadcast, { mp3Only: false, hideRebroadcasts: true })).toBe(false);
	expect(passesCheckboxes(rebroadcast, { mp3Only: false, hideRebroadcasts: false })).toBe(true);
});

it('the fav options are the sorted genre union and each show once, sorted by title', () => {
	const loved = [
		{ ...episode('a', '2026-10-01', 'Beta'), genres: ['Jungle', 'Dubstep'] },
		{ ...episode('b', '2026-10-02', 'Alpha'), genres: [] },
		{ ...episode('c', '2026-10-03', 'Beta'), showSlug: 'a', genres: ['Dubstep', 'Grime'] },
	];

	expect(favOptions(loved)).toEqual({
		genres: ['Dubstep', 'Grime', 'Jungle'],
		shows: [
			{ slug: 'b', title: 'Alpha' },
			{ slug: 'a', title: 'Beta' },
		],
	});
});

it('an episode without genres only matches all genres, and a show matches by slug', () => {
	const tagged = { ...episode('a', '2026-10-01', 'Beta'), genres: ['Jungle'] };
	const untagged = episode('b', '2026-10-02', 'Alpha');

	expect(matchesFavFilters(tagged, { genre: 'Jungle', show: null })).toBe(true);
	expect(matchesFavFilters(tagged, { genre: 'Grime', show: null })).toBe(false);
	expect(matchesFavFilters(untagged, { genre: null, show: null })).toBe(true);
	expect(matchesFavFilters(untagged, { genre: 'Jungle', show: null })).toBe(false);
	expect(matchesFavFilters(tagged, { genre: 'Jungle', show: 'a' })).toBe(true);
	expect(matchesFavFilters(tagged, { genre: 'Jungle', show: 'b' })).toBe(false);
});

it('the stations of episodes list each station once', () => {
	const onKool = { ...episode('b', '2026-10-03', 'Gamma'), station: 'Kool FM' };

	expect(
		stationsOf([episode('a', '2026-10-01', 'Beta'), onKool, episode('c', '2026-10-02', 'Alpha')]),
	).toEqual(['Rinse FM', 'Kool FM']);
	expect(stationsOf([])).toEqual([]);
});

it("picks each subscribed show's newest episode before hiding, so an older one never stands in", () => {
	const ofShow = (id: string, date: string, showSlug: string) => ({
		...episode(id, date, showSlug),
		showSlug,
	});

	const newestA = ofShow('a2', '2026-10-02', 'a');
	const olderA = ofShow('a1', '2026-10-01', 'a');
	const newestB = ofShow('b2', '2026-10-02', 'b');
	const olderB = ofShow('b1', '2026-10-01', 'b');
	const unsubscribed = ofShow('c1', '2026-10-03', 'c');
	const list = [unsubscribed, newestA, newestB, olderA, olderB];

	expect(newestPerShow(list, ['a', 'b'], () => false)).toEqual([newestA, newestB]);
	expect(newestPerShow(list, ['a', 'b'], (e) => e === newestB)).toEqual([newestA]);
});

it('a hard-wrapped description is joined back up, keeping the breaks that end a sentence', () => {
	const wrapped = [
		'Since 2003 Paul Rose – aka Scuba – has released productions covering the',
		'entire spectrum of electronic music, revelling in the creative process,',
		'and bucking expectations. He’s released five critically acclaimed artist',
		'albums and crafted mixes for the DJ Kicks, fabric, and Ostgut Ton, winning',
		'a DJ Mag Best Live Act award along the way.',
		'He remains one of the industry’s most astute tastemakers.',
	].join('\n');

	expect(unwrap(wrapped)).toBe(
		'Since 2003 Paul Rose – aka Scuba – has released productions covering the entire spectrum of electronic music, revelling in the creative process, and bucking expectations. He’s released five critically acclaimed artist albums and crafted mixes for the DJ Kicks, fabric, and Ostgut Ton, winning a DJ Mag Best Live Act award along the way.\nHe remains one of the industry’s most astute tastemakers.',
	);
});

it('a list keeps its lines', () => {
	const tracklist =
		'Burial - Archangel\nScuba - Adrenalin\nMount Kimbie - Maybes (Extended Mix)\nPhotek - Ni Ten Ichi Ryu';

	expect(unwrap(tracklist)).toBe(tracklist);
});

it('a truncated description ends in an ellipsis with nothing but a letter or digit before it', () => {
	const description = ['Since 2003 Paul Rose.', 'He immersed the UK-centric dubstep movement.'];

	expect(truncate(description, 2)).toEqual(['Since 2003…']);
	expect(truncate(description, 4)).toEqual(['Since 2003 Paul Rose…']);
	expect(truncate(description, 8)).toEqual(['Since 2003 Paul Rose.', 'He immersed the UK…']);
});
