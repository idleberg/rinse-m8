<script lang="ts">
	import { invoke } from '@tauri-apps/api/core';
	import { listen } from '@tauri-apps/api/event';
	import { getCurrentWindow } from '@tauri-apps/api/window';
	import { bluesky } from '#lib/bluesky.svelte';
	import ConfirmDialog from '#lib/components/ConfirmDialog.svelte';
	import DownloadStatus from '#lib/components/DownloadStatus.svelte';
	import Palette from '#lib/components/Palette.svelte';
	import Player from '#lib/components/Player.svelte';
	import ShareDialog from '#lib/components/ShareDialog.svelte';
	import UpdateBanner from '#lib/components/UpdateBanner.svelte';
	import WhatsNew from '#lib/components/WhatsNew.svelte';
	import { confirm } from '#lib/confirm.svelte';
	import { directory } from '#lib/directory.svelte';
	import { downloads } from '#lib/downloads.svelte';
	import { available, type Episode, type Show, type ShowPage } from '#lib/episodes';
	import { episodes } from '#lib/episodes.svelte';
	import { errors } from '#lib/errors.svelte';
	import { filters } from '#lib/filters.svelte';
	import { lastfm } from '#lib/lastfm.svelte';
	import { findLatest } from '#lib/latest.svelte';
	import { formatTime } from '#lib/listen';
	import { openShow, openTab, tabs } from '#lib/navigation';
	import { player } from '#lib/player.svelte';
	import { settings } from '#lib/settings.svelte';
	import { theme } from '#lib/theme.svelte';
	import { toast } from '#lib/toast.svelte';
	import { updates } from '#lib/updates.svelte';
	import { afterNavigate, beforeNavigate, goto } from '$app/navigation';
	import { page } from '$app/state';

	let { children } = $props();

	/** The built app launches at tauri://localhost, a custom scheme, whose URL has an empty path rather than "/" */
	const pathname = $derived(page.url.pathname || '/');

	/** Settings swap light and dark, to stand apart from the other pages. */
	const inverted = $derived(pathname === '/settings');

	/** The page scrolls inside <main>, between the bars, rather than the window */
	let main: HTMLElement;

	/** Each page's scroll position as it was left, by URL */
	const scrolled = new Map<string, number>();

	errors.init();
	theme.load();
	settings.init();
	lastfm.init();
	bluesky.init();
	updates.init();

	episodes.init();
	filters.init();
	directory.init();
	player.init();
	downloads.init({
		openQueue: () => goto('/downloads'),
	});

	// A click on a new-episode notification opens its show, refetched so the new episode is listed
	listen<Show>('open-show', (event) => openShow(event.payload.slug)).catch(errors.report);

	// A share link waits in the backend, so one that launched the app is taken once this listens. Its episode plays or
	// queues as the Play behaviour setting says. A link with a time asks to play from there instead.
	async function playLinkedEpisode() {
		const link = await invoke<[string, string, number | null] | null>('take_opened_link');

		if (!link) {
			return;
		}

		const [slug, id, time] = link;

		// Already playing: refetching and replaying would only reload the audio
		if (id === player.playing && time === null) {
			toast.show("You're already playing this episode.");

			return;
		}

		// The show is refetched, so an episode not cached yet is found. The reply is the whole cache.
		const fetched = await invoke<ShowPage>('refresh_show', { slug });
		episodes.replace(fetched.episodes);

		let episode = fetched.episodes.find((e) => e.id === id);

		// A 404 stays cached until the next update checks again, but Rinse often uploads a new episode's mp3 days late
		if (episode?.mp3 && episode.mp3Found === false) {
			const cache = await invoke<Episode[]>('recheck_mp3', { id });
			episode = cache.find((e) => e.id === id);
		}

		// Rinse's show endpoint leaves out flagged rebroadcasts, and a link with one's id carries nothing that finds the original
		if (!episode) {
			throw new Error("Rinse doesn't list this episode, so it can't be played.");
		}

		if (!available(episode)) {
			throw new Error("The shared episode can't be played.");
		}

		if (time === null) {
			await player.playOrQueue(episode, true);

			return;
		}

		const play = await confirm({
			title: 'Play',
			message: `Play ${episode.showTitle} from ${formatTime(time)}?`,
			primaryAction: 'Play',
			secondaryAction: 'Cancel',
		});

		if (play) {
			await player.play(episode, time);
		}
	}

	const playLinked = () => playLinkedEpisode().catch(errors.report);

	listen('open-link', playLinked).then(playLinked).catch(errors.report);

	// The tray menu's Settings item, which has already shown the window
	listen('open-settings', () => goto('/settings')).catch(errors.report);

	// SvelteKit only scrolls the window, so <main> is scrolled here: a new page starts at the top, and Back or Forward
	// returns to where the page was left.
	// ponytail: kept by URL, not by history entry, so a URL that's in the history twice shares one position
	beforeNavigate(({ from }) => {
		if (from) {
			scrolled.set(from.url.href, main.scrollTop);
		}
	});

	afterNavigate(({ to, type }) => {
		main.scrollTop = (type === 'popstate' && to && scrolled.get(to.url.href)) || 0;
	});

	// The Dock badge counts Latest without seen episodes; undefined clears it.
	// ponytail: the clock isn't reactive, so an episode that becomes old under the "Seen after" setting stays counted
	// until the episodes, seen list or settings next change; add a timer if that lag shows
	$effect(() => {
		const count = settings.stored.unseenBadge ? findLatest({ showSeen: false }).length : 0;

		getCurrentWindow()
			.setBadgeCount(count || undefined)
			.catch(errors.report);
	});
</script>

<!-- With Tauri's file drop off, a dropped file would otherwise open in the window. Cmd+K (Ctrl+K off macOS) focuses the page's filter input -->
<svelte:window
	ondragover={(event) => event.dataTransfer?.types.includes('Files') && event.preventDefault()}
	ondrop={(event) => event.dataTransfer?.types.includes('Files') && event.preventDefault()}
	onkeydown={(event) => {
		const modifier = navigator.userAgent.includes('Mac') ? event.metaKey : event.ctrlKey;
		const search = document.querySelector<HTMLInputElement>('main input[type="search"]');

		if (modifier && event.key.toLowerCase() === 'k' && search) {
			event.preventDefault();
			search.select();
		}
	}}
/>

<UpdateBanner />

<!-- Inverted with Settings, so the whole bar flips and the active tab still meets the inverted page without a seam -->
<nav class="tab-bar" class:inverted>
	{#each tabs as [path, label] (path)}
		<!-- Favs is a heart, labelled for screen readers and on hover -->
		<button type="button" class="tab"
			aria-current={pathname === path ? 'page' : undefined}
			aria-label={path === '/favs' ? label : undefined}
			title={path === '/favs' ? label : undefined}
			onclick={() => openTab(path)}
		>
			{#if path === '/favs'}
				<svg viewBox="0 0 16 16" data-icon="heart" aria-hidden="true">
					<path d="M8 13.5C8 13.5 1.5 9.5 1.5 5.5 1.5 3.5 3 2 4.75 2 6.25 2 7.5 3 8 4.25 8.5 3 9.75 2 11.25 2 13 2 14.5 3.5 14.5 5.5 14.5 9.5 8 13.5 8 13.5z" />
				</svg>
			{:else}
				{label}
			{/if}
		</button>
	{/each}
</nav>

<!-- Inverted with Settings, so its red follows the page's appearance -->
{#if errors.message}
	<p class="error-banner" class:inverted role="alert">
		{errors.message}
		<button type="button" class="icon" aria-label="Dismiss" title="Dismiss" onclick={errors.clear}>
			<svg viewBox="0 0 16 16" data-icon="close" aria-hidden="true">
				<path d="M4 4l8 8M12 4l-8 8" />
			</svg>
		</button>
	</p>
{/if}

<main class:inverted bind:this={main}>
	{@render children()}
</main>

<div class="bars">
	<!-- Always in the page, so screen readers announce a new message. Inverted with Settings, so it stays the page's reverse. -->
	<p class="toast" class:inverted role="status" hidden={!toast.message}>
		{toast.message}
		{#if toast.action}
			<button type="button" onclick={toast.act}>{toast.action.label}</button>
		{/if}
	</p>
	<DownloadStatus />
	<!-- TESTING: the player bar in the page's colours reversed, hover states included -->
	<Player inverted={!inverted} />
</div>

<ConfirmDialog />

<Palette />

<WhatsNew />

<ShareDialog />

<!-- Imported only in dev, so release builds drop the panel and its shortcut -->
{#if import.meta.env.DEV}
	{#await import('#lib/components/DevPanel.svelte') then { default: DevPanel }}
		<DevPanel />
	{/await}
{/if}

<style>
	nav {
		/* Above the window frame, so a focused tab can cover the top line. The nav draws that line itself instead. */
		position: relative;
		z-index: 3;
		box-sizing: border-box;
		display: flex;
		gap: 1px;
		/* As tall as the player bar, the nav's own lines included */
		height: 40px;
		border-block: 1px solid var(--ink);
		/* TESTING: reversed tab colours. The bar and idle tabs are ink; active or hovered tabs are paper. */
		background: var(--ink);
		color: var(--paper);
	}

	/* Full-height cells. Each draws a 1px ring just outside itself, onto the nav's lines and into the gaps, so every tab is boxed on all four sides. Ink, not currentColor, so it doesn't vanish beside the active tab. */
	nav button {
		border: none;
		padding: 0 1rem;
		white-space: nowrap;
		box-shadow: 0 0 0 1px var(--ink);
	}

	/* Hovered tabs are paper too, unless the theme sets a highlight. The active one keeps its paper fill either way, so
	   it still opens into the page. */
	nav button:where(:hover:not([aria-current="page"])) {
		background: var(--highlight, var(--paper));
		color: var(--on-highlight, var(--ink));
	}

	/* A paper strip over the ring's bottom edge, so the active tab opens into the page below */
	nav button:where([aria-current="page"]) {
		background: var(--paper);
		color: var(--ink);
		box-shadow:
			0 1px var(--paper),
			0 0 0 1px var(--ink);
	}

	/* A block, so the button centers it on the cell like the uppercase labels. Inline, vertical-align: middle centers it on the x-height and sits it 1.5px low. */
	nav svg {
		display: block;
		width: 1em;
		height: 1em;
		fill: none;
		stroke: currentColor;
		stroke-width: 1.5;
	}

	/* Settings sits at the right edge */
	nav button:last-child {
		margin-left: auto;
	}

	/* The ring at the window's edge is offscreen, so the outline's outer pixel is too. The shadow restores the 2px there.
	   States go in :where(), here and below, so themes can override them. */
	nav button:first-child:where(:focus-visible) {
		box-shadow: inset 2px 0 var(--focus);
	}

	nav button:last-child:where(:focus-visible) {
		box-shadow: inset -2px 0 var(--focus);
	}

	/* The only part that scrolls. It takes the height the bars leave, however many of them show, so its scrollbar runs
	   from the bars above to the bars below. */
	main {
		flex: 1;
		overflow: auto;
		padding: 1rem;
	}

	/* A column, so the Settings footer's auto margin can push it to the bottom */
	main.inverted {
		display: flex;
		flex-direction: column;
	}

	/* For the toast, which sits just above */
	.bars {
		position: relative;
	}

	/* Centred just above the bars, in the page's colours reversed. Scoped, so it beats .inverted's own colours. */
	.toast {
		position: absolute;
		bottom: calc(100% + 1rem);
		left: 50%;
		transform: translateX(-50%);
		margin: 0;
		padding: 0.5rem 1rem;
		background: var(--ink);
		color: var(--paper);
		text-transform: var(--case);
		white-space: nowrap;
	}

	.toast button {
		margin-left: 1ch;
	}

	/* The global hover fills with ink, which is the toast's background here, so it fills with paper instead */
	.toast button:where(:hover) {
		border-color: var(--paper);
		background: var(--paper);
		color: var(--ink);
	}

	.error-banner {
		display: flex;
		gap: 1rem;
		align-items: center;
		justify-content: space-between;
		margin: 0;
		padding: 0.5rem 1rem;
		/* Selectable, so an error can be copied into a bug report */
		-webkit-user-select: text;
		/* Redefined, so hovered buttons invert to white on red */
		--ink: white;
		--paper: var(--accent);
		background: var(--paper);
		color: var(--ink);
	}
</style>
