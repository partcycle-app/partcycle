import type { HandleClientError } from '@sveltejs/kit/hooks';
import { version } from '$app/env';
import { goto } from '$app/navigation';
import { resolve } from '$app/paths';
import { page } from '$app/state';
import { api } from '#lib/api/client.js';
import { takeEarly } from '#lib/api/early.js';
import { forgetOnWrite } from '#lib/shared/data.js';
import { reportError } from '#lib/shared/client-errors.js';

export function init(): void {
	forgetOnWrite();
	api.use({ onRequest: ({ request }) => takeEarly(request) });

	// A session that ends while the app is open: whichever request notices it
	// first leads to the sign-in. When the app opens, the (app) layout does
	// that; screens outside of (app) work without a session.
	api.use({
		onResponse({ response }) {
			if (response.status === 401 && page.route.id?.startsWith('/(app)') === true) {
				void goto(resolve('/sign-in'));
			}
		}
	});

	// While developing, the console is enough.
	if (!import.meta.env.DEV) {
		window.addEventListener('error', ({ error }) => {
			void reportError(error, page.route.id, version);
		});
		window.addEventListener('unhandledrejection', ({ reason }) => {
			void reportError(reason, page.route.id, version);
		});
	}
}

/** Errors while a page loads or renders; SvelteKit catches those itself. */
export const handleError: HandleClientError = ({ kind, error, event }) => {
	if (kind !== 'unknown') {
		return;
	}
	// eslint-disable-next-line no-console -- as without this hook
	console.error(error);
	if (!import.meta.env.DEV) {
		void reportError(error, event.route.id, version);
	}
};
