<script lang="ts">
	import { appearance, appearances } from '#lib/appearance.svelte';
	import { directory } from '#lib/directory.svelte';
	import { downloads } from '#lib/downloads.svelte';
	import { episodes } from '#lib/episodes.svelte';
	import { errors } from '#lib/errors.svelte';
	import { lastfm } from '#lib/lastfm.svelte';
	import { openShow, openTab, tabs } from '#lib/navigation';
	import { onOff, Palette, type PaletteCommand, playEntries, settingEntries, showEntries } from '#lib/palette';
	import { player } from '#lib/player.svelte';
	import { autoDownloadModes, imageStyles, playBehaviours, settings, showOrders } from '#lib/settings.svelte';
	import { theme, themes } from '#lib/theme.svelte';

	const id = $props.id();

	const tabEntries: PaletteCommand[] = tabs.map(([path, label]) => ({ key: `tab:${path}`, text: `Tab: ${label}`, run: () => openTab(path) }));

	const palette = new Palette(tabEntries);

	let dialog: HTMLDialogElement;
	let input = $state('');
	let active = $state(0);

	/** Bumped after each pick, which reorders the recent and learned picks. */
	let picks = $state(0);

	/** A new array only when an entry comes or goes, so typing doesn't hand the matcher every episode again. Subscribed
	 * shows are listed before the show directory has loaded. */
	const entries = $derived([
		...tabEntries,
		...player.commands,
		...showEntries([...(directory.shows ?? []), ...settings.stored.subscriptions], openShow),
		...playEntries(episodes.list, downloads.queue.downloaded, settings.subscribed, player.playOrQueue),
		...settingEntries('Appearance', appearances, appearance.current, appearance.pick),
		...settingEntries('Theme', [...Object.entries(themes), ...theme.custom.map((custom) => [custom.value, custom.name] as const)], theme.current, theme.pick),
		...settingEntries('Image Style', imageStyles, settings.stored.imageStyle, (value) => settings.save('imageStyle', value)),
		...settingEntries('”My Shows” Order', showOrders, settings.stored.showOrder, (value) => settings.save('showOrder', value)),
		...settingEntries('Window', onOff, settings.stored.keepRunning, (value) => settings.save('keepRunning', value)),
		...settingEntries('Dock Icon', onOff, settings.stored.unseenBadge, (value) => settings.save('unseenBadge', value)),
		...settingEntries('Automatic Downloads', autoDownloadModes, settings.stored.autoDownloads, (value) => settings.save('autoDownloads', value)),
		...settingEntries('Group by Show', onOff, settings.stored.groupByShow, (value) => settings.save('groupByShow', value)),
		...settingEntries('Play Behaviour', playBehaviours, settings.stored.playBehaviour, (value) => settings.save('playBehaviour', value)),
		...settingEntries('When Finished', onOff, settings.stored.clearPlayer, (value) => settings.save('clearPlayer', value)),
		{ key: 'settings:clear-image-cache', text: 'Settings: Clear Image Cache', run: settings.clearImageCache },
		...(settings.canResetFolder ? [{ key: 'settings:reset-download-folder', text: 'Settings: Reset Download Folder', run: settings.useDefaultFolder }] : []),
		...(lastfm.account?.user ? [{ key: 'settings:disconnect-lastfm', text: 'Settings: Disconnect Last.fm', run: lastfm.disconnect }] : []),
	]);

	const results = $derived.by(() => {
		// biome-ignore lint/suspicious/noUnusedExpressions: read so the results follow a pick
		picks;

		palette.entries = entries;

		return palette.search(input);
	});

	function open() {
		input = '';
		active = 0;
		dialog.showModal();
	}

	/** Closes first, so focus is back where it was before the entry opens a dialog or another page. Remembers what was
	 * picked for what was typed. */
	async function pick(index: number) {
		const result = results[index];

		if (!result) {
			return;
		}

		dialog.close();
		palette.pick(input, result.entry);
		picks += 1;

		try {
			await result.entry.run();
		} catch (e) {
			errors.report(e);
		}
	}

	function keydown(event: KeyboardEvent) {
		const count = results.length;

		if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
			event.preventDefault();
			active = (active + (event.key === 'ArrowDown' ? 1 : -1) + count) % Math.max(count, 1);
		} else if (event.key === 'Enter') {
			event.preventDefault();
			pick(active);
		}
	}

	/** Runs of marked and unmarked characters, so a match reads as one `<mark>`. Positions count code points. */
	function segments(text: string, marks: number[]) {
		const marked = new Set(marks);
		const runs: { text: string; marked: boolean }[] = [];

		for (const [i, character] of Array.from(text).entries()) {
			const last = runs.at(-1);

			if (last?.marked === marked.has(i)) {
				last.text += character;
			} else {
				runs.push({ text: character, marked: marked.has(i) });
			}
		}

		return runs;
	}

	/** ⌘ on macOS, Ctrl elsewhere, as in VS Code */
	const mac = navigator.userAgent.includes('Mac');

	// Keeps the active option in view as the arrow keys move it
	$effect(() => {
		document.getElementById(`${id}-option-${active}`)?.scrollIntoView({ block: 'nearest' });
	});
</script>

<!-- VS Code's shortcut: ⇧⌘P, or Ctrl+Shift+P off macOS. Not over another dialog, which holds focus of its own. -->
<svelte:window
	onkeydown={(event) => {
		if ((mac ? event.metaKey : event.ctrlKey) && event.shiftKey && event.key.toLowerCase() === 'p' && !document.querySelector('dialog[open]')) {
			event.preventDefault();
			open();
		}
	}}
/>

<!-- A modal: focus stays inside, Esc or a press outside closes it, and the page behind is inert -->
<dialog
	bind:this={dialog}
	aria-label="Command palette"
	onmousedown={(event) => {
		// The backdrop's events target the dialog itself. Not on click, which a text selection dragged out of the field fires too.
		if (event.target === dialog) {
			// Keeps the focus that closing restores
			event.preventDefault();
			dialog.close();
		}
	}}
>
	<input
		type="text"
		role="combobox"
		aria-label="Find a command"
		aria-expanded="true"
		aria-controls="{id}-listbox"
		aria-autocomplete="list"
		aria-activedescendant={results.length > 0 ? `${id}-option-${active}` : undefined}
		spellcheck="false"
		autocomplete="off"
		bind:value={input}
		oninput={() => {
			active = 0;
		}}
		onkeydown={keydown}
	/>

	<div id="{id}-listbox" class="listbox" role="listbox" aria-label="Results">
		{#each results as result, i (result.entry.key)}
			<!-- The combobox keeps focus and handles the keyboard, pointing at the active option (ARIA 1.2) -->
			<!-- svelte-ignore a11y_click_events_have_key_events -->
			<!-- biome-ignore lint/a11y/useKeyWithClickEvents: the combobox handles the keyboard -->
			<div
				id="{id}-option-{i}"
				class={['option', { divided: !result.recent && results[i - 1]?.recent }]}
				role="option"
				tabindex="-1"
				aria-selected={i === active}
				onclick={() => pick(i)}
			>
				{#each segments(result.entry.text, result.marks) as run, j (j)}{#if run.marked}<mark>{run.text}</mark>{:else}{run.text}{/if}{/each}
			</div>
		{/each}
	</div>

	<p class="visually-hidden" role="status">
		{results.length} result{results.length === 1 ? '' : 's'}
	</p>
</dialog>

<style>
	dialog {
		width: min(72ch, calc(100vw - 4rem));
		margin-top: 15vh;

		/* Only the list scrolls: a modal dialog scrolls itself by default, here for the status' margin */
		overflow: hidden;
		text-transform: var(--case);
	}

	input {
		box-sizing: border-box;
		width: 100%;
		border: none;
		border-bottom: 1px solid currentColor;
		padding: 0.5rem 1ch;
		background: none;
		font: inherit;
		color: inherit;
	}

	/* The field holds focus while the palette is open, so the caret is indicator enough and the line stays 1px */
	input:focus-visible {
		outline: none;
	}

	.listbox {
		max-height: 50vh;
		overflow-y: auto;
	}

	.option {
		padding: 0.25rem 1ch;
		overflow: hidden;
		cursor: default;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	/* Divides the recent picks from the rest */
	.divided {
		border-top: 1px solid currentColor;
	}

	/* The active option is inverted, like the active tab */
	.option[aria-selected="true"] {
		background: var(--ink);
		color: var(--paper);
	}

	/* Matched characters: bold and underlined, so they stand out without a colour of their own */
	mark {
		background: none;
		color: inherit;
		font-weight: 700;
		text-decoration: underline;
	}
</style>
