import { api, problemOf } from '#lib/api/client.js';
import type { components } from '#lib/api/schema.js';

type Schemas = components['schemas'];

/** A ride and what it did to the parts. */
export interface RideView {
	ride: Schemas['Activity'];
	/** `null` when they could not be loaded; the ride still shows. */
	effects: Schemas['ActivityEffects'] | null;
}

/** Failed to load a ride: `status` is 404 for one that isn't there (or not the user's). */
export class RideLoadError extends Error {
	readonly status: number;

	constructor(status: number, message: string) {
		super(message);
		this.status = status;
	}
}

export async function loadRideView(fetch: typeof globalThis.fetch, id: string): Promise<RideView> {
	const params = { path: { id } };
	const [ride, effects] = await Promise.all([
		api.GET('/v1/activities/{id}', { fetch, params }),
		api.GET('/v1/activities/{id}/effects', { fetch, params })
	]);
	if (ride.data === undefined) {
		const problem = problemOf(ride);
		throw new RideLoadError(ride.response.status, problem.detail ?? problem.title);
	}
	return { ride: ride.data, effects: effects.data ?? null };
}
