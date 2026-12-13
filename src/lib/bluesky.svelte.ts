import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { confirm } from './confirm.svelte';
import { errors } from './errors.svelte';

/** The Bluesky account that loves are posted to. Its app password stays on the Rust side. */
class Bluesky {
	/** The connected account's handle, or null while disconnected. */
	handle = $state<string | null>(null);
	/** While Bluesky checks the details. */
	connecting = $state(false);

	// Arrow functions, so they can be passed as callbacks such as `onclick={bluesky.disconnect}`

	connect = async (handle: string, password: string) => {
		errors.clear();
		this.connecting = true;

		try {
			this.handle = await invoke<string>('connect_bluesky', { handle, password });
		} catch (e) {
			errors.report(e);
		} finally {
			this.connecting = false;
		}
	};

	disconnect = async () => {
		errors.clear();

		if (
			!(await confirm({
				title: 'Disconnect Bluesky',
				message: `Disconnect @${this.handle} from Bluesky?`,
				primaryAction: 'Disconnect',
				secondaryAction: 'Cancel',
			}))
		) {
			return;
		}

		try {
			await invoke('disconnect_bluesky');
			this.handle = null;
		} catch (e) {
			errors.report(e);
		}
	};

	init() {
		invoke<string | null>('get_bluesky')
			.then((handle) => {
				this.handle = handle;
			})
			.catch(errors.report);

		// Sent when Bluesky rejects the login, for example after the user revoked the app password
		listen('bluesky-disconnected', () => {
			this.handle = null;
		}).catch(errors.report);
	}
}

export const bluesky = new Bluesky();
