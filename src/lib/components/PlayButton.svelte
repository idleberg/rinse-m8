<script lang="ts">
	import { player } from '#lib/player.svelte';
</script>

<!-- Plays or pauses the main player, as the player bar and the share dialog do -->
{#if player.paused}
	<button type="button" class="icon" aria-label="Play" title="Play" onclick={player.resume}>
		<svg viewBox="0 0 16 16" data-icon="play" aria-hidden="true">
			<path d="M4 2.5l9 5.5-9 5.5z" />
		</svg>
	</button>
{:else}
	<button type="button" class="icon" aria-label="Pause" title="Pause" onclick={player.pause}>
		<svg viewBox="0 0 16 16" data-icon="pause" aria-hidden="true">
			<path d="M5 3v10M11 3v10" />
		</svg>
	</button>
{/if}
