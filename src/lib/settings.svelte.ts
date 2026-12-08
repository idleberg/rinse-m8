import { invoke } from '@tauri-apps/api/core';
import { open, save } from '@tauri-apps/plugin-dialog';
import { choose, confirm, type Option, pick } from './confirm.svelte';
import type { Show, ShowOrder } from './episodes';
import { errors } from './errors.svelte';
import type { Options } from './palette';
import { toast } from './toast.svelte';

export interface Stored {
	subscriptions: Show[];
	seen: string[];
	downloadFolder: string | null;
	autoDownloads: AutoDownloads;
	/** Slugs of the shows enabled for auto-download while `autoDownloads` is `selected`. */
	autoDownloadShows: string[];
	/** Whether new downloads go into a folder named after their show inside the download folder. */
	groupByShow: boolean;
	keepRunning: boolean;
	/** Whether the Dock icon shows how many episodes the Dashboard's Latest lists. */
	unseenBadge: boolean;
	/** Whether the player empties once the last episode ends, with nothing queued or repeating. */
	clearPlayer: boolean;
	/** In hours. */
	updateInterval: number;
	/** In hours, or 0 to check only at launch. */
	appUpdateInterval: number;
	/** In weeks, or 0 for never: how old an episode must be to count as seen. */
	seenAfter: number;
	imageStyle: ImageStyle;
	showOrder: ShowOrder;
	playBehaviour: PlayBehaviour;
}

/** How show and episode artwork looks in the Player tab and the show view. */
export type ImageStyle = 'original' | 'dithered' | 'grayscale';

/** Which subscribed shows get their new episodes downloaded. */
export type AutoDownloads = 'off' | 'selected' | 'all';

/** What PLAY on an episode row does while another episode plays. */
export type PlayBehaviour = 'ask' | 'play' | 'queue';

// The menus' choices, shared by the Settings view and the palette
export const imageStyles: Options<ImageStyle> = [
	['original', 'Original'],
	['grayscale', 'Black & white'],
	['dithered', 'Dithered'],
];

export const showOrders: Options<ShowOrder> = [
	['alphabetical', 'Alphabetical'],
	['subscribed', 'Subscription date'],
	['lastUpdated', 'Last updated'],
];

export const autoDownloadModes: Options<AutoDownloads> = [
	['off', 'Off'],
	['selected', 'Selected shows'],
	['all', 'All subscribed shows'],
];

export const playBehaviours: Options<PlayBehaviour> = [
	['ask', 'Always ask'],
	['play', 'Always play'],
	['queue', 'Always queue'],
];

const jsonFilters = [{ name: 'JSON', extensions: ['json'] }];

/** A part of the export file, picked in the Export and Import dialogs. */
type Section = 'subscriptions';

/** An export file, as `read_export` reads it. A section the file lacks is missing. */
interface ExportFile {
	version: number;
	subscriptions?: unknown[];
}

/** A dialog's checkbox for the section, ticked only while there's something to export or import. */
function section(key: Section, label: string, available: boolean): Option<Section> {
	return { key, label, checked: available, disabled: !available };
}

/** How long the unsubscribe toast shows, in milliseconds: long enough to reach its UNDO button. */
const undoShownFor = 5000;

/** The stored settings, subscriptions included, and the changes the Settings view and subscribe buttons make. */
class Settings {
	stored = $state<Stored>({
		subscriptions: [],
		seen: [],
		downloadFolder: null,
		autoDownloads: 'off',
		autoDownloadShows: [],
		groupByShow: false,
		keepRunning: true,
		unseenBadge: true,
		clearPlayer: false,
		updateInterval: 6,
		appUpdateInterval: 24,
		seenAfter: 0,
		imageStyle: 'original',
		showOrder: 'subscribed',
		playBehaviour: 'ask',
	});
	/** `Rinse M8` in the OS music folder, used while no folder is stored, or null where there's no music folder. */
	defaultFolder = $state<string | null>(null);
	/** Where downloads go: the stored folder, else the default one. */
	folder = $derived(this.stored.downloadFolder ?? this.defaultFolder);
	/** Whether a chosen folder could give way to the default one. */
	canResetFolder = $derived(Boolean(this.stored.downloadFolder && this.defaultFolder));
	/** Show slugs. */
	subscribed = $derived(this.stored.subscriptions.map((s) => s.slug));
	/** Show slugs, while their subscribe or unsubscribe runs. */
	subscribing = $state<string[]>([]);
	/** While an import subscribes to the file's shows. */
	importing = $state(false);
	/** In bytes, or null until measured. */
	imageCacheSize = $state<number | null>(null);

	// Arrow functions, so they can be passed as callbacks such as `onclick={settings.chooseFolder}`

	/** Asks for a download folder and saves it, resolving false if the dialog was cancelled or saving failed. */
	chooseFolder = async () => {
		errors.clear();

		try {
			const folder = await open({
				directory: true,
				title: 'Choose a download folder',
				defaultPath: this.folder ?? undefined,
			});

			if (!folder) {
				return false;
			}

			await invoke('set_settings', { patch: { downloadFolder: folder } });
			this.stored.downloadFolder = folder;

			return true;
		} catch (e) {
			errors.report(e);

			return false;
		}
	};

	/** Forgets the chosen folder, once confirmed, so downloads go to the default one again. */
	useDefaultFolder = async () => {
		errors.clear();

		if (
			!(await confirm({
				title: 'Reset Download Folder',
				message: `Reset the download folder to ${this.defaultFolder}?`,
				primaryAction: 'Reset',
				secondaryAction: 'Cancel',
			}))
		) {
			return;
		}

		try {
			await invoke('set_settings', { patch: { downloadFolder: null } });
			this.stored.downloadFolder = null;
		} catch (e) {
			errors.report(e);
		}
	};

	/** Measured afresh each time the Settings view opens, since show views fill the cache. */
	measureImageCache = () =>
		invoke<number>('get_image_cache_size')
			.then((size) => {
				this.imageCacheSize = size;
			})
			.catch(errors.report);

	/** Clears the cached show images once confirmed, keeping the old size if clearing fails. */
	clearImageCache = async () => {
		errors.clear();

		if (
			!(await confirm({
				title: 'Clear Image Cache',
				message: 'Clear the cached show images?',
				primaryAction: 'Clear',
				secondaryAction: 'Cancel',
			}))
		) {
			return;
		}

		try {
			await invoke('clear_image_cache');
			this.imageCacheSize = 0;
		} catch (e) {
			errors.report(e);
		}
	};

	/** Resolves true once there's a download folder, asking for one if neither a stored nor a default one exists. */
	ensureFolder = async () => Boolean(this.folder) || this.chooseFolder();

	/** The `image` scheme URL `src` in the stored image style. Each style has its own URL, so the webview never mixes
	 * up copies from different styles. */
	styled = (src: string) => {
		const style = this.stored.imageStyle;

		return style === 'original' ? src : `${src}?style=${style}`;
	};

	/** Saves a checkbox, interval or menu choice, and puts the stored value back if saving fails. */
	async save<
		K extends
			| 'autoDownloads'
			| 'groupByShow'
			| 'keepRunning'
			| 'unseenBadge'
			| 'clearPlayer'
			| 'updateInterval'
			| 'appUpdateInterval'
			| 'seenAfter'
			| 'imageStyle'
			| 'showOrder'
			| 'playBehaviour',
	>(key: K, value: Stored[K]) {
		const previous = this.stored[key];

		errors.clear();
		this.stored[key] = value;

		try {
			await invoke('set_settings', { patch: { [key]: value } });
		} catch (e) {
			this.stored[key] = previous;
			errors.report(e);
		}
	}

	/** Why the show's auto-download can't be toggled, or undefined if it can. Only subscribed shows are polled, so a
	 * flag on any other show would do nothing. */
	autoDownloadBlocked(slug: string) {
		if (!this.subscribed.includes(slug)) {
			return 'Subscribe to the show to auto-download it';
		}

		return {
			off: 'Auto-download is off in Settings',
			selected: undefined,
			all: 'All subscribed shows auto-download',
		}[this.stored.autoDownloads];
	}

	/** Enables or disables the show's auto-download. Enabling asks for a download folder first if none is set, and
	 * does nothing if that dialog is cancelled. */
	async setAutoDownload(slug: string, enabled: boolean) {
		if (enabled && !(await this.ensureFolder())) {
			return;
		}

		errors.clear();

		try {
			this.stored = await invoke<Stored>('set_auto_download', { slug, enabled });
		} catch (e) {
			errors.report(e);
		}
	}

	/** Subscribes to the show, asking about auto-download as the Auto-downloads setting says, or unsubscribes with a
	 * toast that offers to undo it. */
	async toggle(show: Show) {
		if (!this.subscribed.includes(show.slug)) {
			return this.#subscribe(show);
		}

		await this.#run(show, async () => {
			this.stored = await invoke<Stored>('unsubscribe', { slug: show.slug });

			// Skipped if the show was subscribed again meanwhile, so UNDO never unsubscribes. UNDO neither asks nor
			// touches the auto-download flag, which the unsubscribe kept.
			// ponytail: subscribing again appends the show, so it drops to the bottom of the subscribed order; the backend
			// would need to restore its index to keep it in place
			toast.show(`You unsubscribed from ${show.title}`, undoShownFor, {
				label: 'Undo',
				run: () =>
					this.subscribed.includes(show.slug)
						? undefined
						: this.#run(show, async () => {
								this.stored = await invoke<Stored>('subscribe', {
									slug: show.slug,
									title: show.title,
								});
							}),
			});
		});
	}

	async #subscribe(show: Show) {
		const mode = this.stored.autoDownloads;
		let download = false;

		if (mode === 'selected') {
			const choice = await choose({
				title: 'Subscribe',
				message: `Download new episodes of ${show.title} automatically?`,
				primaryAction: 'Also download',
				secondaryAction: 'Only subscribe',
			});

			if (!choice) {
				return;
			}

			download = choice === 'primary';
		}

		await this.#run(show, async () => {
			this.stored = await invoke<Stored>('subscribe', { slug: show.slug, title: show.title });

			// All subscribed shows download without a folder check, as they do with the flag unset
			if (mode === 'all') {
				this.stored = await invoke<Stored>('set_auto_download', { slug: show.slug, enabled: true });
			}
		});

		// After the subscribe, so a cancelled folder dialog still leaves the show subscribed
		if (download && this.subscribed.includes(show.slug)) {
			await this.setAutoDownload(show.slug, true);
		}
	}

	/** Runs a subscribe or unsubscribe of the show, disabling its buttons meanwhile and reporting a failure. */
	async #run(show: Show, change: () => Promise<void>) {
		errors.clear();
		this.subscribing.push(show.slug);

		try {
			await change();
		} catch (e) {
			errors.report(e);
		} finally {
			this.subscribing = this.subscribing.filter((s) => s !== show.slug);
		}
	}

	/** Subscribes to the shows in a file chosen by the user, keeping the existing subscriptions. */
	/** Asks for a file, then which of its sections to apply. */
	importFile = async () => {
		errors.clear();

		try {
			const path = await open({ title: 'Import', filters: jsonFilters });

			if (!path) {
				return;
			}

			const file = await invoke<ExportFile>('read_export', { path });
			const sections = await pick({
				title: 'Import',
				message: 'Choose what to import.',
				primaryAction: 'Import',
				secondaryAction: 'Cancel',
				options: [
					section(
						'subscriptions',
						`Subscriptions (${file.subscriptions?.length ?? 0})`,
						Boolean(file.subscriptions),
					),
				],
			});

			if (!sections) {
				return;
			}

			this.importing = true;
			this.stored = await invoke<Stored>('import_file', {
				file: Object.fromEntries(
					Object.entries(file).filter(
						([key]) => key === 'version' || sections.includes(key as Section),
					),
				),
			});
		} catch (e) {
			errors.report(e);
		} finally {
			this.importing = false;
		}
	};

	/** Asks which sections to export, then where to. */
	exportFile = async () => {
		errors.clear();

		const sections = await pick({
			title: 'Export',
			message: 'Choose what to export.',
			primaryAction: 'Export…',
			secondaryAction: 'Cancel',
			options: [section('subscriptions', 'Subscriptions', this.subscribed.length > 0)],
		});

		if (!sections) {
			return;
		}

		try {
			const path = await save({
				title: 'Export',
				defaultPath: 'rinse-m8.json',
				filters: jsonFilters,
			});

			if (path) {
				await invoke('export_file', {
					path,
					sections: Object.fromEntries(sections.map((key) => [key, true])),
				});
			}
		} catch (e) {
			errors.report(e);
		}
	};

	init() {
		invoke<Stored>('get_settings')
			.then((loaded) => {
				this.stored = loaded;
			})
			.catch(errors.report);

		invoke<string | null>('get_default_folder')
			.then((folder) => {
				this.defaultFolder = folder;
			})
			.catch(errors.report);
	}
}

export const settings = new Settings();
