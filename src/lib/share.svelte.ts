import type { Episode } from './episodes';

/** The episode `ShareDialog` shares, and the button that gets focus back when it closes. */
class Sharing {
	episode = $state<Episode | null>(null);
	opener: HTMLElement | null = null;

	/** Opens the dialog for the main player's episode. */
	open(episode: Episode, opener: HTMLElement) {
		this.opener = opener;
		this.episode = episode;
	}

	close() {
		this.episode = null;
	}
}

export const sharing = new Sharing();
