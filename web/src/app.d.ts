// See https://svelte.dev/docs/kit/types#app.d.ts
declare global {
	namespace App {
		// interface Error {}
		interface PageState {
			/** Part shown in the detail panel of the wide bike page. */
			part?: string;
		}
	}
}

export {};
