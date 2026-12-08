import { getCurrentWindow } from '@tauri-apps/api/window';
import type { Options } from './palette';

/** Light or dark, overriding the system appearance. app.html sets it at first paint from the same storage key. */
type Override = 'light' | 'dark';

/** Where `undefined` follows the system appearance. */
export const appearances: Options<Override | undefined> = [
	['light', 'Light'],
	[undefined, 'System'],
	['dark', 'Dark'],
];

const storageKey = 'theme';

/** The title bar follows the window's theme, not the page's. */
// ponytail: set only once the app loads, so with an override it shows the system theme for a moment at launch; persist it in Rust settings if that shows
function setTitleBar(value: Override | undefined) {
	getCurrentWindow()
		.setTheme(value ?? null)
		.catch(console.error);
}

/** The appearance, set as `data-theme` on the root, shared by the Settings toggle and the palette. */
class Appearance {
	current = $state(document.documentElement.dataset.theme as Override | undefined);

	constructor() {
		setTitleBar(this.current);
	}

	pick = (value: Override | undefined) => {
		const root = document.documentElement;

		this.current = value;

		if (value) {
			root.dataset.theme = value;
			localStorage.setItem(storageKey, value);
		} else {
			delete root.dataset.theme;
			localStorage.removeItem(storageKey);
		}

		setTitleBar(value);
	};
}

export const appearance = new Appearance();
