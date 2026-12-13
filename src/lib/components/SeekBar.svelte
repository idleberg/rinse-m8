<script lang="ts">
	import { formatTime } from '#lib/listen';
	import { player } from '#lib/player.svelte';
</script>

<!-- The main player's playhead, as the player bar and the share dialog show it. Styled by `.seek-bar` in app.css. -->
<input
	type="range"
	class="seek-bar"
	aria-label="Seek"
	aria-valuetext={player.duration ? `${formatTime(player.currentTime)} of ${formatTime(player.duration)}` : undefined}
	min="0"
	max={player.duration || 0}
	step="any"
	disabled={!player.duration}
	style:--progress={player.duration ? player.currentTime / player.duration : 0}
	value={player.currentTime}
	oninput={(e) => player.seek(e.currentTarget.valueAsNumber)}
/>
