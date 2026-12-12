import { errors } from './errors.svelte';
import { toast } from './toast.svelte';

/** Copies a link and confirms it with a toast. */
export async function copyLink(link: string) {
	try {
		await navigator.clipboard.writeText(link);
	} catch (e) {
		errors.report(e);

		return;
	}

	toast.show('Link copied to clipboard');
}
