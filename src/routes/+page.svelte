<script lang="ts">
	import EpisodeFilters from '#lib/components/EpisodeFilters.svelte';
	import EpisodeTable from '#lib/components/EpisodeTable.svelte';
	import ShowSection from '#lib/components/ShowSection.svelte';
	import { defaultSort, orderSections, sortEpisodes } from '#lib/episodes';
	import { episodes } from '#lib/episodes.svelte';
	import { filters } from '#lib/filters.svelte';
	import { findLatest } from '#lib/latest.svelte';
	import { player } from '#lib/player.svelte';
	import { settings } from '#lib/settings.svelte';

	let showSeen = $state(false);

	/** The table's, so Play all goes in the order shown. */
	let sort = $state(defaultSort);

	const latestLimit = 15;
	let latestExpanded = $state(false);

	const filteredEpisodes = $derived(episodes.list.filter(filters.matchesEpisode));

	const showSections = $derived(
		orderSections(
			settings.stored.subscriptions.map((show) => ({
				show,
				episodes: filteredEpisodes.filter((episode) => episode.showSlug === show.slug),
			})),
			settings.stored.showOrder,
		),
	);

	const latest = $derived(findLatest({ showSeen }));
</script>

<EpisodeFilters shared bind:mp3Only={filters.mp3Only} bind:hideRebroadcasts={filters.hideRebroadcasts}>
	<label>
		<input type="checkbox" bind:checked={showSeen} />
		show seen
	</label>
</EpisodeFilters>

{#if settings.stored.subscriptions.length}
	<section class="latest">
		<header>
			<h2>Latest</h2>
			{#if latest.length}
				<button
					type="button"
					class="icon"
					aria-label="Play all"
					title="Play all"
					onclick={() => player.playAll(sortEpisodes(latest, sort))}
				>
					<svg viewBox="0 0 16 16" data-icon="play" aria-hidden="true">
						<path d="M4 2.5l9 5.5-9 5.5z" />
					</svg>
				</button>
			{/if}
		</header>
		{#if latest.length}
			<EpisodeTable
				episodes={latest}
				limit={latestExpanded ? undefined : latestLimit}
				markable
				subscribable
				bind:sort
			/>
			{#if latest.length > latestLimit}
				<button type="button" aria-expanded={latestExpanded} onclick={() => {
					latestExpanded = !latestExpanded;
				}}>
					{latestExpanded ? 'Show less' : `Show all (${latest.length})`}
				</button>
			{/if}
		{:else if episodes.loading}
			<p role="status">Loading episodes…</p>
		{:else}
			<p>No episodes match the filters</p>
		{/if}
	</section>
{/if}

<!-- The else only covers having no subscriptions, a show whose episodes are all filtered out is hidden -->
{#each showSections as section (section.show.slug)}
	{#if section.episodes.length}
		<ShowSection show={section.show} episodes={section.episodes} />
	{/if}
{:else}
	<p>
		Subscribe to a show from the <a href="/schedule">schedule</a> or pick one from the <a href="/shows">shows</a> to see
		its episodes here
	</p>
{/each}

<style>
	/* Matches the show sections below it */
	.latest {
		margin: 0 0 2rem;
	}

	.latest header {
		display: flex;
		gap: 1rem;
		align-items: center;
		margin: 0 0 0.5rem;
	}

	.latest h2 {
		margin: 0;
		font-size: 1.25rem;
		text-transform: var(--case);
	}

	.latest > button {
		margin-top: 0.5rem;
	}

	.latest p {
		text-transform: var(--case);
		color: var(--muted);
	}
</style>
