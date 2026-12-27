import type { MediaQuery } from 'svelte/reactivity';

/**
 * A view for some screens only, whose code the others never load. The `load`
 * of its page waits for it (`ready`), so it is there with the data.
 */
export class LazyView<C> {
	readonly #fits: Pick<MediaQuery, 'current'>;
	readonly #load: () => Promise<{ default: C }>;
	#loaded = $state.raw<C | null>(null);

	constructor(fits: Pick<MediaQuery, 'current'>, load: () => Promise<{ default: C }>) {
		this.#fits = fits;
		this.#load = load;
	}

	/** The view if it is for this screen; until it is loaded, the other one stays. */
	get current(): C | null {
		return this.#fits.current ? this.#loaded : null;
	}

	/** Loads the view if it is for this screen. */
	async ready(): Promise<void> {
		if (this.#fits.current && this.#loaded === null) {
			this.#loaded = (await this.#load()).default;
		}
	}

	/** Call it while the page is set up: loads the view when the window becomes wide enough. */
	follow(): void {
		$effect(() => {
			// Without it the view of the narrow screen stays, which works, too.
			this.ready().catch(() => undefined);
		});
	}
}
