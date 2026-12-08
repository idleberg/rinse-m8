/// <reference types="bun" />

import { expect, test as it } from 'bun:test';
import { filterSettings } from './settings-filter';

const general = {
	heading: 'General',
	settings: ['Image style Original Black & white Dithered', 'Window keep running in menu bar'],
};

it('shows a setting whose own text contains the query, ignoring case', () => {
	expect(filterSettings([general], 'DITHERED')).toEqual([[true, false]]);
});

it('shows every setting in a section whose heading matches', () => {
	const downloads = { heading: 'Downloads', settings: ['Folder Change…', 'Group by show'] };

	expect(filterSettings([general, downloads], 'downloads')).toEqual([
		[false, false],
		[true, true],
	]);
});

it('matches across the line breaks and indents of rendered markup', () => {
	const themes = {
		heading: 'General',
		settings: ['Custom themes add a folder, styling the\n\t\t\ttheme parts'],
	};

	expect(filterSettings([themes], 'styling the theme')).toEqual([[true]]);
});

it('shows every setting for an empty query', () => {
	expect(filterSettings([general], '')).toEqual([[true, true]]);
});
