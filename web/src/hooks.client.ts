import { goto } from '$app/navigation';
import { resolve } from '$app/paths';
import { page } from '$app/state';
import { api } from '#lib/api/client.js';

export function init(): void {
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
}
