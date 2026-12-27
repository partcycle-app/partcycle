import { goto, refreshAll } from '$app/navigation';
import { resolve } from '$app/paths';
import { api, offline, problemOf } from './api/client.js';
import type { components } from './api/schema';
import { forgetLists } from './data.js';
import { isRevoked } from './intervals.js';
import { dismissToast, showToast, toasts } from './toast.svelte.js';

type Connection = components['schemas']['Connection'];
type Integration = components['schemas']['Integration'];

const params = { path: { provider: 'intervals' as const } };

/** Shared by all screens, as a sync goes on while the user moves around. */
export const link = $state({
	/** A sync was asked for and its result is not here yet. */
	syncing: false,
	/** Disconnected, but the step waits behind an Undo toast. */
	disconnecting: false
});

/** The linked account; `null` too while a disconnect waits for its toast. */
export function connectionOf(integration: Integration | null): Connection | null {
	return link.disconnecting ? null : (integration?.connection ?? null);
}

/** How often to ask whether a sync is through, and when to stop asking. */
const askEvery = 1500;
const giveUpAfter = 120_000;

const wait = (ms: number): Promise<void> => new Promise((done) => setTimeout(done, ms));

/**
 * Waits for the sync that runs in the background: it is through once
 * `synced_at` is no longer `before`. Then all screens load again.
 */
export async function watchSync(before: Connection['synced_at']): Promise<void> {
	if (link.syncing) {
		return;
	}
	link.syncing = true;
	try {
		const end = Date.now() + giveUpAfter;
		while (Date.now() < end) {
			await wait(askEvery);
			let result;
			try {
				result = await api.GET('/v1/integrations/{provider}', { params });
			} catch {
				// No connection for a moment; the sync does not need us.
				continue;
			}
			if (result.response.status === 401 || result.response.status === 404) {
				// Signed out or disconnected meanwhile.
				return;
			}
			const connection = result.data;
			if (connection === undefined) {
				continue;
			}
			if (isRevoked(connection)) {
				forgetLists();
				await refreshAll();
				showToast('Intervals.icu ended our access', {
					label: 'Connect again',
					run: () => goto(resolve('/(app)/more/intervals'))
				});
				return;
			}
			if ((connection.synced_at ?? null) !== (before ?? null)) {
				// The rides came in without the app.
				forgetLists();
				await refreshAll();
				showToast('Your rides are up to date');
				return;
			}
		}
		showToast('Syncing takes longer than usual. New rides show up once it is done.');
	} finally {
		link.syncing = false;
	}
}

/** "Sync now": asks for the rides of the last days. */
export async function syncNow(connection: Connection): Promise<void> {
	if (link.syncing) {
		return;
	}
	let failure: string | null = null;
	link.syncing = true;
	try {
		const result = await api.POST('/v1/integrations/{provider}/sync', { params });
		if (!result.response.ok) {
			const problem = problemOf(result);
			failure = problem.detail ?? problem.title;
		}
	} catch {
		failure = offline.detail ?? offline.title;
	} finally {
		link.syncing = false;
	}
	if (failure !== null) {
		showToast(`Could not sync. ${failure}`);
		return;
	}
	await watchSync(connection.synced_at);
}

let pending: Promise<void> | null = null;

async function unlink(): Promise<void> {
	let done = false;
	try {
		const { response } = await api.DELETE('/v1/integrations/{provider}', {
			params,
			keepalive: true
		});
		// 404: disconnected already, e.g. on another device.
		done = response.ok || response.status === 404;
	} catch {
		// No connection.
	}
	if (!done) {
		showToast('Intervals.icu could not be disconnected. It is still connected.');
	}
	await refreshAll();
	link.disconnecting = false;
}

/** Unlinks the account once the Undo toast is gone. */
export function disconnect(): void {
	link.disconnecting = true;
	showToast(
		'Disconnected Intervals.icu',
		{
			label: 'Undo',
			run: () => {
				link.disconnecting = false;
			}
		},
		() => {
			pending = unlink();
			return pending;
		}
	);
}

/** Takes a waiting disconnect now, so that it can't undo a new link. */
export async function settleDisconnect(): Promise<void> {
	if (link.disconnecting && toasts.current !== null) {
		dismissToast(toasts.current.id);
	}
	await pending;
	pending = null;
}
