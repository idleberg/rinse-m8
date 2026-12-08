<script lang="ts">
	import { confirmation } from '#lib/confirm.svelte';

	const id = $props.id();

	let dialog: HTMLDialogElement;
	let secondary: HTMLButtonElement;

	/** The button last clicked outside the dialog. WebKit doesn't focus buttons on click, so the native focus return misses it. */
	let opener: HTMLElement | null = null;

	$effect(() => {
		if (!confirmation.question || dialog.open) {
			return;
		}

		// Esc closes without setting it, so the last choice would linger
		dialog.returnValue = '';
		dialog.showModal();

		// Not the first button, `[×]`, so pressing Enter by accident does nothing
		secondary.focus();
	});
</script>

<!-- Captured, so it's recorded before the click's own handler opens the dialog -->
<svelte:window
	onclickcapture={(event) => {
		if (!dialog.open && event.target instanceof Element) {
			// A flyout entry is hidden by the time the dialog closes, so its trigger takes the focus instead
			const flyout = event.target.closest('[role="menu"]');

			opener = flyout
				? document.querySelector(`[aria-controls="${flyout.id}"]`)
				: event.target.closest('button');
		}
	}}
/>

<!-- A modal: focus stays inside, Esc closes it, and the page behind is inert -->
<dialog
	bind:this={dialog}
	aria-labelledby="{id}-title"
	onclose={() => {
		opener?.focus();

		const { returnValue } = dialog;

		confirmation.answer(returnValue === 'primary' || returnValue === 'secondary' ? returnValue : undefined);
	}}
>
	<form method="dialog">
		<header class="dialog-header">
			<h2 id="{id}-title">{confirmation.question?.title}</h2>
			<button type="submit" class="plain dialog-close" value="cancel" aria-label="Close">[×]</button>
		</header>
		<div class="dialog-body">
			<p>{confirmation.question?.message}</p>
			{#each confirmation.question?.options ?? [] as option (option.key)}
				<label><input type="checkbox" bind:checked={option.checked} disabled={option.disabled} /> {option.label}</label>
			{/each}
		</div>
		<footer>
			<button type="submit" value="secondary" bind:this={secondary}>{confirmation.question?.secondaryAction}</button>
			<button
				type="submit"
				value="primary"
				aria-label={confirmation.question?.primaryName}
				disabled={confirmation.question?.options?.every((o) => !o.checked)}
			>
				{confirmation.question?.primaryAction}
			</button>
		</footer>
	</form>
</dialog>

<style>
	dialog {
		border: 1px solid currentColor;
		padding: 0;
		background: var(--paper);
		color: var(--ink);
	}

	/* A line between the parts */
	header,
	.dialog-body {
		background: linear-gradient(currentColor, currentColor) left bottom / 100% 1px no-repeat;
	}

	header {
		display: flex;
		justify-content: space-between;
		align-items: center;
		gap: 2ch;
		/* One more pixel below, since the line sits inside the padding */
		padding: 0.25rem 1ch calc(0.25rem + 1px);
	}

	h2 {
		margin: 0;
		font-size: inherit;
		text-transform: var(--case);
	}

	.dialog-body {
		padding: 1rem 1ch;
	}

	p {
		margin: 0;
	}

	label {
		display: block;
	}

	p + label {
		margin-top: 0.5rem;
	}

	footer {
		display: flex;
		justify-content: flex-end;
		gap: 1ch;
		padding: 0.5rem 1ch;
	}
</style>
