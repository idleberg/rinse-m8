<script lang="ts">
	import { appearance, appearances } from '#lib/appearance.svelte';
</script>

<fieldset aria-label="Appearance">
	{#each appearances as [value, label] (label)}
		<button type="button" aria-pressed={appearance.current === value} onclick={() => appearance.pick(value)}>{label}</button>
	{/each}
</fieldset>

<style>
	fieldset {
		display: flex;
		margin: 0;
		border: none;
		padding: 0;
	}

	button + button {
		border-left: none;
	}
</style>
