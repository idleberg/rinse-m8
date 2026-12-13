<script lang="ts">
	import { untrack } from 'svelte';
	import { copyLink } from '#lib/clipboard';
	import PlayButton from '#lib/components/PlayButton.svelte';
	import SeekBar from '#lib/components/SeekBar.svelte';
	import { episodes } from '#lib/episodes.svelte';
	import { formatTime, parseTime } from '#lib/listen';
	import { player } from '#lib/player.svelte';
	import { sharing } from '#lib/share.svelte';

	/** How far the back and forward buttons seek, in seconds. */
	const skipSeconds = 10;

	const id = $props.id();

	let dialog: HTMLDialogElement;
	let checkbox: HTMLInputElement;
	let withTimestamp = $state(false);
	/** Whether the time field has focus, so the playhead doesn't overwrite what's being typed. */
	let timeFocused = $state(false);
	const timeText = $derived(
		timeFocused ? untrack(() => formatTime(player.currentTime)) : formatTime(player.currentTime),
	);

	$effect(() => {
		if (!sharing.episode || dialog.open) {
			return;
		}

		dialog.showModal();
		checkbox.focus();
	});

	// The controls drive whatever the main player has, so once it moves on, a timestamp would belong to another episode
	$effect(() => {
		if (sharing.episode && player.episode?.id !== sharing.episode.id) {
			dialog.close();
		}
	});

	function copy() {
		if (sharing.episode) {
			copyLink(episodes.shareLink(sharing.episode, withTimestamp ? player.currentTime : undefined));
		}

		dialog.close();
	}
</script>

<!-- A modal like the confirm dialog. Not a form, so Enter in the time field seeks rather than submitting. -->
<dialog
	bind:this={dialog}
	aria-labelledby="{id}-title"
	onclose={() => {
		withTimestamp = false;
		sharing.opener?.focus();
		sharing.close();
	}}
>
	<header class="dialog-header">
		<h2 id="{id}-title">Share with M8</h2>
		<button type="button" class="plain dialog-close" aria-label="Close" onclick={() => dialog.close()}>[×]</button>
	</header>
	<div class="dialog-body">
		<label><input type="checkbox" bind:checked={withTimestamp} bind:this={checkbox} /> Share timestamp</label>
		{#if withTimestamp}
			<!-- These drive the main player, so the timestamp is wherever it's playing -->
			<div class="controls">
				<PlayButton />
				<SeekBar />
				<div class="buttons">
					<button
						type="button"
						class="icon"
						aria-label="Seek back {skipSeconds} seconds"
						title="Seek back {skipSeconds} seconds"
						disabled={!player.duration}
						onclick={() => player.seek(player.currentTime - skipSeconds)}
					>
						<svg viewBox="0 0 16 16" data-icon="seek-back" aria-hidden="true">
							<path d="M8 3l-5 5 5 5M13 3l-5 5 5 5" />
						</svg>
					</button>
					<!-- Takes h:mm:ss, m:ss or seconds; anything else reverts to the playhead -->
					<input
						type="text"
						class="time"
						aria-label="Time"
						value={timeText}
						disabled={!player.duration}
						onfocus={() => {
							timeFocused = true;
						}}
						onblur={() => {
							timeFocused = false;
						}}
						onchange={(e) => {
							const seconds = parseTime(e.currentTarget.value);

							if (seconds === null) {
								e.currentTarget.value = formatTime(player.currentTime);
							} else {
								player.seek(seconds);
							}
						}}
					/>
					<button
						type="button"
						class="icon"
						aria-label="Seek forward {skipSeconds} seconds"
						title="Seek forward {skipSeconds} seconds"
						disabled={!player.duration}
						onclick={() => player.seek(player.currentTime + skipSeconds)}
					>
						<svg viewBox="0 0 16 16" data-icon="seek-forward" aria-hidden="true">
							<path d="M3 3l5 5-5 5M8 3l5 5-5 5" />
						</svg>
					</button>
				</div>
			</div>
		{/if}
	</div>
	<footer class="dialog-footer">
		<button type="button" onclick={() => dialog.close()}>Cancel</button>
		<button type="button" onclick={copy}>Copy link</button>
	</footer>
</dialog>

<style>
	dialog {
		width: 60ch;
		max-width: calc(100% - 2rem);
	}

	label {
		display: block;
	}

	/* Play, then the seek bar taking the rest, then the time between its skip buttons */
	.controls {
		display: flex;
		gap: 1rem;
		align-items: center;
		margin-top: 0.5rem;
	}

	.time {
		box-sizing: content-box;
		width: 7ch;
		border: 1px solid currentColor;
		padding: 0 0.5ch;
		background: none;
		font-variant-numeric: tabular-nums;
	}
</style>
