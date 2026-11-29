<script lang="ts">
	import PlayerControls from '#lib/components/PlayerControls.svelte';
	import { player } from '#lib/player.svelte';

	let { inverted = false }: { inverted?: boolean } = $props();
</script>

{#if player.episode?.mp3}
	<footer class="player-bar" class:inverted>
		<PlayerControls />
		<!-- biome-ignore lint/a11y/useMediaCaption: Rinse has no captions for its mixes -->
		<audio
			bind:this={player.audio}
			src={player.src}
			bind:paused={player.paused}
			bind:currentTime={player.currentTime}
			bind:duration={player.duration}
			bind:volume={player.volume}
			preload="metadata"
			onloadedmetadata={player.handleLoadedMetadata}
			ontimeupdate={player.handleTimeUpdate}
			onseeked={player.handleSeeked}
			onplay={player.handlePlay}
			onpause={player.handlePause}
			onended={player.handleEnded}
			onerror={player.handleError}
		></audio>
	</footer>
{/if}

<style>
	/* As tall as the tab bar. No line of its own, since its fill sets it off from the page. A column rather than a grid,
	   whose track would grow to the title's full width and overflow a narrow window. */
	footer {
		box-sizing: border-box;
		display: flex;
		flex-direction: column;
		justify-content: center;
		height: 40px;
		padding: 0 1rem;
		background: var(--paper);
	}
</style>
