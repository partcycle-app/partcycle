import { goto } from '$app/navigation';
import { page } from '$app/state';
import type { SetupPart } from './setup.js';
import type { SetupRule } from './setup-rules.js';

/** The part that gets a reminder, and the one being changed if any. */
export interface ReminderTarget {
	part: SetupPart;
	changing: SetupRule | null;
}

/** Ids of the buttons that open the page for a reminder. */
export const addReminderId = (part: SetupPart): string => `add-reminder:${part.path}`;
export const changeReminderId = (rule: SetupRule): string => `change-reminder:${rule.key}`;

/**
 * The page for one reminder in the setup of a bike. It has an entry in the
 * history of its own, so the browser's way back leads to the setup, not out
 * of it. Create it while a component starts.
 */
export class SetupReminding {
	/** Set here, as after a reload the setup is empty and its reminder is gone. */
	#opened = $state.raw<ReminderTarget | null>(null);
	readonly target = $derived(page.state.reminder === true ? this.#opened : null);

	constructor() {
		let last: ReminderTarget | null = null;
		$effect(() => {
			const { target } = this;
			if (target === null && last !== null) {
				// The keyboard goes on where it was.
				const { part, changing } = last;
				const button =
					(changing === null ? null : document.getElementById(changeReminderId(changing))) ??
					document.getElementById(addReminderId(part));
				button?.focus({ preventScroll: true });
				button?.scrollIntoView({ block: 'nearest' });
			}
			last = target;
		});
	}

	open(part: SetupPart, changing: SetupRule | null): void {
		const isOpen = this.target !== null;
		this.#opened = { part, changing };
		if (!isOpen) {
			// eslint-disable-next-line svelte/no-navigation-without-resolve -- stays on this page
			void goto(page.url.href, { shallow: true, state: { reminder: true } });
		}
	}

	close(): void {
		if (this.target !== null) {
			history.back();
		}
	}
}
