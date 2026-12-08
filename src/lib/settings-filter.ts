/** A Settings section's text as rendered: its heading, and each setting's label, description, options and lists. */
export interface SettingsSection {
	heading: string;
	settings: string[];
}

/** Which settings show for the query, for each section in order; a match in the heading shows the whole section.
 * Plain substring matching, case ignored: fuzzy matching would hit most of the long descriptions for short queries.
 * Whitespace runs count as one space, since the rendered text keeps the markup's line breaks and indents. */
export function filterSettings(sections: SettingsSection[], query: string) {
	const needle = query.toLowerCase();
	const matches = (text: string) => text.replace(/\s+/gu, ' ').toLowerCase().includes(needle);

	return sections.map(({ heading, settings }) =>
		settings.map((text) => matches(heading) || matches(text)),
	);
}
