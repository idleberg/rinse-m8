import { invoke } from '@tauri-apps/api/core';
import { open, save } from '@tauri-apps/plugin-dialog';
import { appearance } from './appearance.svelte';
import { type Option, pick } from './confirm.svelte';
import type { Episode } from './episodes';
import { episodes } from './episodes.svelte';
import { errors } from './errors.svelte';
import { player } from './player.svelte';
import {
	appUpdateIntervals,
	portable,
	type Stored,
	seenAfterWeeks,
	settings,
	updateIntervals,
} from './settings.svelte';
import { theme } from './theme.svelte';

const jsonFilters = [{ name: 'JSON', extensions: ['json'] }];

/** A part of the export file, picked in the Export and Import dialogs. */
type Section = 'subscriptions' | 'favourites' | 'settings';

/** An export file, as `read_export` reads it. A section the file lacks is missing. */
interface ExportFile {
	version: number;
	subscriptions?: unknown[];
	favourites?: Episode[];
	settings?: Record<string, unknown>;
}

/** A dialog's checkbox for the section, ticked only while there's something to export or import. */
function section(key: Section, label: string, available: boolean): Option<Section> {
	return { key, label, checked: available, disabled: !available };
}

/** The export file's sections, written and applied here, as they gather the settings, loves, theme and appearance. */
class Transfer {
	/** While an import applies the file's sections. */
	importing = $state(false);

	// Arrow functions, so they can be passed as callbacks such as `onclick={transfer.importFile}`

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
					section(
						'favourites',
						`Favourites (${file.favourites?.length ?? 0})`,
						Boolean(file.favourites),
					),
					section('settings', 'Settings', Boolean(file.settings)),
				],
			});

			if (!sections) {
				return;
			}

			this.importing = true;

			// Applied slowest last, each kept when a later one fails
			if (file.settings && sections.includes('settings')) {
				await importSettings(file.settings);
			}

			if (file.favourites && sections.includes('favourites')) {
				episodes.replace(
					await invoke<Episode[]>('import_favourites', { episodes: file.favourites }),
				);
				await player.addLoves(file.favourites.map((e) => e.id));
			}

			if (file.subscriptions && sections.includes('subscriptions')) {
				settings.stored = await invoke<Stored>('import_subscriptions', {
					subscriptions: file.subscriptions,
				});
			}
		} catch (e) {
			errors.report(e);
		} finally {
			this.importing = false;
		}
	};

	/** Asks which sections to export, then where to. */
	exportFile = async () => {
		errors.clear();

		// As FAVS lists them, without the loved ids missing from the cache
		const favourites = player.lovedIds.flatMap((id) => episodes.all.find((e) => e.id === id) ?? []);
		const sections = await pick({
			title: 'Export',
			message: 'Choose what to export.',
			primaryAction: 'Export…',
			secondaryAction: 'Cancel',
			options: [
				section('subscriptions', 'Subscriptions', settings.subscribed.length > 0),
				section('favourites', 'Favourites', favourites.length > 0),
				section('settings', 'Settings', true),
			],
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
					sections: {
						subscriptions: sections.includes('subscriptions'),
						favourites: sections.includes('favourites') ? favourites : undefined,
						settings: sections.includes('settings') ? preferences() : undefined,
					},
				});
			}
		} catch (e) {
			errors.report(e);
		}
	};
}

/** The settings section: the portable settings plus the theme and appearance, `null` while it follows the system. */
function preferences() {
	return {
		...Object.fromEntries(portable.map((key) => [key, settings.stored[key]])),
		theme: theme.current,
		appearance: appearance.current ?? null,
	};
}

/** Saves the file's portable settings, then picks its appearance, and its theme if that exists here. Every value is
 * checked before anything is saved; other keys are ignored. */
async function importSettings(file: Record<string, unknown>) {
	const { theme: name, appearance: value } = file;

	if (name !== undefined && typeof name !== 'string') {
		throw new Error(`unsupported theme ${JSON.stringify(name)}`);
	}

	if (value !== undefined && value !== null && value !== 'light' && value !== 'dark') {
		throw new Error(`unsupported appearance ${JSON.stringify(value)}`);
	}

	// The backend only checks these are whole numbers, and a huge interval wraps `setInterval`'s delay round to 0.
	// 0 checks for app updates only at launch, which older versions offered.
	const choices = {
		updateInterval: updateIntervals,
		appUpdateInterval: [0, ...appUpdateIntervals],
		seenAfter: seenAfterWeeks,
	};

	for (const [key, allowed] of Object.entries(choices)) {
		if (Object.hasOwn(file, key) && !allowed.includes(file[key] as number)) {
			throw new Error(`unsupported ${key} ${JSON.stringify(file[key])}`);
		}
	}

	// The backend checks the rest before it saves any
	const patch = Object.fromEntries(
		portable.filter((key) => Object.hasOwn(file, key)).map((key) => [key, file[key]]),
	);

	await invoke('set_settings', { patch });
	Object.assign(settings.stored, patch);

	if (value !== undefined) {
		appearance.pick(value ?? undefined);
	}

	if (name !== undefined && theme.has(name)) {
		theme.pick(name);
	}
}

export const transfer = new Transfer();
