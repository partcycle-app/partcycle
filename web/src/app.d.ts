// See https://svelte.dev/docs/kit/types#app.d.ts
declare global {
	namespace App {
		// interface Error {}
		interface PageState {
			/** Part shown in the detail panel of the wide bike page. */
			part?: string;
			/** Ride shown in the detail pane of the wide rides page; empty once it is closed. */
			ride?: string;
			/** Entry shown in the detail pane of the wide bike log; empty once it is closed. */
			entry?: string;
			/** "Add part" shows the page for setting up a reminder. */
			reminder?: boolean;
			/** The sign-in says that the account is gone. */
			accountDeleted?: boolean;
		}
	}
}

export {};
