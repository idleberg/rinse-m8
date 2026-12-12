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
		<footer class="dialog-footer">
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
	p {
		margin: 0;
	}

	label {
		display: block;
	}

	p + label {
		margin-top: 0.5rem;
	}
</style>
