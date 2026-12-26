import { ok, type Api, type Schemas } from './fixtures.ts';
import { gpxRide } from './gpx.ts';

/** Hours before now, as a Date. */
export function hoursAgo(hours: number): Date {
	return new Date(Date.now() - hours * 3_600_000);
}

/** The day of `date` as a date input takes it, in the time zone of the browser and the tests. */
export function dayInput(date: Date): string {
	const pad = (n: number): string => String(n).padStart(2, '0');
	return `${String(date.getFullYear())}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/**
 * A gravel bike with a chain, built a day ago: what the setup guide will
 * create once it exists in the web app.
 */
export async function bikeWithChain(api: Api, names = { bike: 'Grinder', chain: 'Chain A' }) {
	const builtAt = hoursAgo(24).toISOString();
	const bike = ok(
		await api.POST('/v1/bikes', {
			body: { name: names.bike, bike_type: 'gravel', is_default: true }
		})
	);
	const chain = ok(
		await api.POST('/v1/components', {
			body: {
				name: names.chain,
				type: 'chain',
				mount: { parent_id: bike.id, slot: 'chain', mounted_at: builtAt }
			}
		})
	);
	return { bike, chain, builtAt };
}

/** Uploads GPX rides like the import screen will. */
export async function importRides(
	api: Api,
	rides: { name: string; start: Date; minutes: number; kmh: number }[],
	bikeId?: string
): Promise<Schemas['ImportReport']> {
	const files = rides.map(
		(ride) => new File([gpxRide(ride)], `${ride.name}.gpx`, { type: 'application/gpx+xml' })
	);
	return ok(
		await api.POST('/v1/activities/import', {
			// openapi-fetch sends FormData as is; the schema types files as strings.
			body: { files: files as unknown as string[], bike_id: bikeId ?? null },
			bodySerializer: (body) => {
				const form = new FormData();
				for (const file of files) {
					form.append('files', file);
				}
				if (body.bike_id !== null && body.bike_id !== undefined) {
					form.append('bike_id', body.bike_id);
				}
				return form;
			}
		})
	);
}
