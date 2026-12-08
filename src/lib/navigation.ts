import { goto } from '$app/navigation';
import { page } from '$app/state';

/** The tabs by path, in the tab bar's order, shared with the palette's `Tab:` entries. */
export const tabs = [
	['/', 'My Shows'],
	['/player', 'Player'],
	['/schedule', 'Schedule'],
	['/shows', 'Shows'],
	['/downloads', 'Downloads'],
	['/favs', 'Favs'],
	['/settings', 'Settings'],
] as const;

/** Opens the tab at `path`, unless it's open already, which would scroll it to the top. Focus stays where it is. The
 * built app launches at tauri://localhost, whose URL has an empty path rather than "/". */
export function openTab(path: string) {
	return (page.url.pathname || '/') !== path && goto(path, { reset: false });
}

/** Opens the show's view. Its load runs again even when the show is already open, so a new episode is listed. */
export function openShow(slug: string) {
	return goto(`/shows/${encodeURIComponent(slug)}`, { invalidateAll: true });
}
