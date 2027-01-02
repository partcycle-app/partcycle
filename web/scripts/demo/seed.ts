/**
 * Fills an empty account with the demo garage: bikes with their parts,
 * 14 months of rides, services, measurements, swaps and service rules. Goes
 * through the API only, so everything obeys the same rules as real data.
 */
import type { Client } from 'openapi-fetch';
import { gpxRide } from '../../e2e/support/gpx.ts';
import type { components, paths } from '../../src/lib/api/schema';
import { bikes, chains, fastWheels, type BikeKey, type Part } from './garage.ts';
import { DAY, DAYS, daysBefore, demoRides, type Ride } from './rides.ts';

type Api = Client<paths>;
type Schemas = components['schemas'];

/** A part's id, where it was mounted when, and how far it had come before. */
interface Fitted {
	id: string;
	bike: BikeKey;
	type: Schemas['ComponentType'];
	stints: { from: number; to: number }[];
	earlierMetres: number;
}

/** What an indoor ride wears; the rest stands still on a trainer. */
const turnsIndoors = new Set<Schemas['ComponentType']>([
	'bike',
	'chain',
	'cassette',
	'bottom_bracket'
]);

const HOUR = 3_600_000;
const iso = (time: number): string => new Date(time).toISOString();
const date = (time: number): string => iso(time).slice(0, 10);

function ok<T>(result: { data?: T; error?: unknown; response: Response }): T {
	if (result.data === undefined) {
		const { url, status } = result.response;
		throw new Error(`${url} answered ${String(status)}: ${JSON.stringify(result.error)}`);
	}
	return result.data;
}

export async function seedDemo(api: Api, now = new Date()): Promise<{ rides: number }> {
	const rides = demoRides(now);
	const garage = await Garage.create(api, now, rides);
	await garage.swapParts();
	await garage.addRides();
	await garage.maintain();
	await garage.addRules();
	await garage.addConflict();
	return { rides: rides.length };
}

class Garage {
	private readonly api: Api;
	private readonly now: Date;
	private readonly rides: Ride[];
	/** Catalog ids by "<brand> <model>". */
	private readonly catalog: Map<string, string>;
	private readonly bikeIds = new Map<BikeKey, string>();
	/** By "<bike>/<path of slots>"; spare and replaced parts by a name of their own. */
	private readonly parts = new Map<string, Fitted>();

	private constructor(api: Api, now: Date, rides: Ride[], catalog: Map<string, string>) {
		this.api = api;
		this.now = now;
		this.rides = rides;
		this.catalog = catalog;
	}

	static async create(api: Api, now: Date, rides: Ride[]): Promise<Garage> {
		const garage = new Garage(api, now, rides, await readCatalog(api));
		for (const key of ['gravel', 'road', 'hardtail', 'fully'] as const) {
			await garage.buildBike(key);
		}
		return garage;
	}

	/** Early on the day `days` ago, before that day's ride. */
	private morning(days: number): number {
		return daysBefore(this.now, days) + 6 * HOUR;
	}

	private part(key: string): Fitted {
		const part = this.parts.get(key);
		if (part === undefined) {
			throw new Error(`No demo part ${key}`);
		}
		return part;
	}

	private async buildBike(key: BikeKey): Promise<void> {
		const { name, brand, model, type, price, earlier, parts } = bikes[key];
		const bike = ok(
			await this.api.POST('/v1/bikes', {
				body: {
					name,
					brand,
					model,
					price,
					bike_type: type,
					is_default: key === 'gravel',
					purchased_at: date(this.morning(DAYS + 330)),
					initial_distance: earlier.km * 1000,
					initial_moving_time: earlier.hours * 3600
				}
			})
		);
		this.bikeIds.set(key, bike.id);
		this.parts.set(key, {
			id: bike.id,
			bike: key,
			type: 'bike',
			stints: [{ from: this.morning(DAYS), to: Infinity }],
			earlierMetres: earlier.km * 1000
		});
		await this.addParts(key, key, bike.id, parts, earlier);
	}

	/** Creates parts with everything on them, mounted since the first day. */
	private async addParts(
		bike: BikeKey,
		path: string,
		parentId: string,
		parts: Part[],
		earlier: { km: number; hours: number }
	): Promise<void> {
		for (const part of parts) {
			const key = `${path}/${part.slot}`;
			const mount = { parent_id: parentId, slot: part.slot, mounted_at: iso(this.morning(DAYS)) };
			const id = await this.addPart(key, bike, part, { mount, earlier });
			await this.addParts(bike, key, id, part.parts ?? [], earlier);
		}
	}

	private async addPart(
		key: string,
		bike: BikeKey,
		part: Part,
		options: {
			mount?: Schemas['InitialMount'];
			earlier?: { km: number; hours: number };
			purchased?: number;
			notes?: string;
		} = {}
	): Promise<string> {
		const { mount, earlier = { km: 0, hours: 0 }, purchased, notes } = options;
		const catalogId = part.catalog === undefined ? undefined : this.catalog.get(part.catalog);
		if (part.catalog !== undefined && catalogId === undefined) {
			throw new Error(`The catalog has no ${part.catalog}`);
		}
		const created = ok(
			await this.api.POST('/v1/components', {
				body: {
					type: part.type,
					name: part.name,
					brand: part.brand ?? null,
					model: part.model ?? null,
					subtype: part.subtype ?? null,
					catalog_item_id: catalogId ?? null,
					initial_distance: earlier.km * 1000,
					initial_moving_time: earlier.hours * 3600,
					purchased_at: purchased === undefined ? null : date(purchased),
					notes: notes ?? null,
					mount: mount ?? null
				}
			})
		);
		this.parts.set(key, {
			id: created.id,
			bike,
			type: part.type,
			stints: mount === undefined ? [] : [{ from: Date.parse(mount.mounted_at), to: Infinity }],
			earlierMetres: earlier.km * 1000
		});
		return created.id;
	}

	/** Puts part `next` in the place of `old`, which goes to stock or is retired. */
	private async replace(old: string, next: string, at: number, retire = false): Promise<void> {
		const [from, to] = [this.part(old), this.part(next)];
		ok(
			await this.api.POST('/v1/components/{id}/replace', {
				params: { path: { id: from.id } },
				body: { replacement_id: to.id, at: iso(at), retire }
			})
		);
		const stint = from.stints.at(-1);
		if (stint !== undefined) {
			stint.to = at;
		}
		to.stints.push({ from: at, to: Infinity });
	}

	/** Chains, wheels, and worn parts changed over the months. */
	async swapParts(): Promise<void> {
		await this.rotateGravelChains();
		await this.rideFastWheels();

		// The road chain at the end of its life, before it eats the cassette.
		await this.addPart('road/old-chain', 'road', chains.roadOld, {
			mount: this.onBike('road', 'chain'),
			earlier: { km: 2600, hours: 95 }
		});
		await this.addPart('road/chain', 'road', chains.road, { purchased: this.morning(200) });
		await this.replace('road/old-chain', 'road/chain', this.morning(190), true);

		await this.addPart('hardtail/chain', 'hardtail', chains.hardtail, {
			mount: this.onBike('hardtail', 'chain'),
			earlier: { km: 2400, hours: 165 }
		});
		await this.addPart('fully/chain', 'fully', chains.fully, {
			mount: this.onBike('fully', 'chain'),
			earlier: { km: 900, hours: 78 }
		});

		// Same tire and pads again, new.
		for (const [bike, path, daysAgo] of [
			['road', 'rear_wheel/tire', 150],
			['fully', 'pads_rear', 160]
		] as const) {
			const worn = `${bike}/${path}`;
			const fresh = findPart(bikes[bike].parts, path);
			await this.addPart('fresh', bike, fresh, { purchased: this.morning(daysAgo + 12) });
			await this.replace(worn, 'fresh', this.morning(daysAgo), true);
			this.parts.set(`${bike}/old/${path}`, this.part(worn));
			this.parts.set(worn, this.part('fresh'));
			this.parts.delete('fresh');
		}

		await this.addPart('spare/chain', 'gravel', chains.gravelSpare, {
			purchased: this.morning(45),
			notes: 'Goes on when chain A is worn.'
		});
	}

	private onBike(bike: BikeKey, slot: string): Schemas['InitialMount'] {
		return { parent_id: this.part(bike).id, slot, mounted_at: iso(this.morning(DAYS)) };
	}

	/** Two chains on one cassette: at every waxing the other one goes on. */
	private async rotateGravelChains(): Promise<void> {
		const swaps = this.serviceTimes(this.part('gravel'), { metres: 430_000 }, { metres: 370_000 });
		// Chain A is on the bike today.
		const keys = swaps.length % 2 === 0 ? ['A', 'B'] : ['B', 'A'];
		const [first = 'A', second = 'B'] = keys;
		const chain = { A: chains.gravelA, B: chains.gravelB };
		const earlier = { km: 1400, hours: 65 };
		for (const key of [first, second] as ('A' | 'B')[]) {
			await this.addPart(`gravel/chain-${key}`, 'gravel', chain[key], {
				earlier,
				...(key === first ? { mount: this.onBike('gravel', 'chain') } : {})
			});
		}
		for (const [i, at] of swaps.entries()) {
			const [off, on] = i % 2 === 0 ? [first, second] : [second, first];
			await this.replace(`gravel/chain-${off}`, `gravel/chain-${on}`, at);
		}
	}

	/** A second pair of wheels for two dry months; now in stock with its parts. */
	private async rideFastWheels(): Promise<void> {
		const { front, rear } = fastWheels;
		const purchased = this.morning(260);
		for (const [key, wheel, place] of [
			['fast/rear', rear, 'gravel/rear_wheel'],
			['fast/front', front, 'gravel/front_wheel']
		] as const) {
			const id = await this.addPart(key, 'gravel', wheel, { purchased });
			for (const part of wheel.parts ?? []) {
				const mount = { parent_id: id, slot: part.slot, mounted_at: iso(purchased) };
				await this.addPart(`${key}/${part.slot}`, 'gravel', part, { mount, purchased });
			}
			await this.replace(place, key, this.morning(230));
			await this.replace(key, place, this.morning(170));
			// What hangs on a wheel rode when the wheel did.
			for (const [name, fitted] of this.parts) {
				if (name.startsWith(`${place}/`) || name.startsWith(`${key}/`)) {
					fitted.stints = this.part(name.startsWith(`${key}/`) ? key : place).stints;
				}
			}
		}
	}

	/** The rides a part was on, oldest first. */
	private ridesOf(part: Fitted): Ride[] {
		return this.rides.filter(
			(ride) =>
				ride.bike === part.bike &&
				(ride.type !== 'virtual_ride' || turnsIndoors.has(part.type)) &&
				part.stints.some(
					({ from, to }) => ride.start.getTime() >= from && ride.start.getTime() < to
				)
		);
	}

	/**
	 * When a part was serviced, oldest first: the last time `since` today, so
	 * that its rule stands where the demo wants it, before that every `every`.
	 */
	private serviceTimes(part: Fitted, since: Amount, every: Amount): number[] {
		const first = part.stints[0]?.from ?? Infinity;
		const times: number[] = [];
		if (since.days !== undefined && every.days !== undefined) {
			for (let days = since.days; this.morning(days) > first; days += every.days) {
				times.unshift(this.morning(days));
			}
			return times;
		}
		let left = since.metres ?? (since.hours ?? 0) * 3600;
		for (const ride of this.ridesOf(part).reverse()) {
			left -= since.metres === undefined ? ride.movingTime : ride.distance;
			if (left <= 0) {
				times.unshift(ride.start.getTime() - 2 * HOUR);
				left = every.metres ?? (every.hours ?? 0) * 3600;
			}
		}
		// Not on the very first ride.
		return times.filter((time) => time > first + DAY);
	}

	async addRides(): Promise<void> {
		for (const ride of this.rides) {
			ok(
				await this.api.POST('/v1/activities', {
					body: {
						bike_id: ride.bike === null ? null : this.part(ride.bike).id,
						type: ride.type,
						name: ride.name,
						started_at: ride.start.toISOString(),
						distance: ride.distance,
						moving_time: ride.movingTime,
						elapsed_time: ride.elapsedTime,
						elevation_gain: ride.climb,
						elevation_loss: ride.climb,
						start: ride.from
					}
				})
			);
		}
	}

	private async service(key: string, work: Work): Promise<void> {
		const part = this.part(key);
		const times = work.times ?? this.serviceTimes(part, work.since, work.every);
		const rides = this.ridesOf(part);
		const usageAt = (time: number): number =>
			rides
				.filter((ride) => ride.start.getTime() < time)
				.reduce((sum, ride) => sum + ride.distance, part.earlierMetres);
		const last = usageAt(times.at(-1) ?? 0);
		const first = usageAt(times[0] ?? 0);
		for (const [i, time] of times.entries()) {
			const { wear } = work;
			const measurements: Schemas['ServiceMeasurement'][] = [];
			// Every few services with the gauge, always at the last one.
			if (wear !== undefined && (times.length - 1 - i) % wear.each === 0) {
				const share = last === first ? 1 : (usageAt(time) - first) / (last - first);
				const value = wear.from + (wear.to - wear.from) * share;
				measurements.push({
					kind: wear.kind,
					value: Number(value.toFixed(wear.decimals)),
					tool: wear.tool
				});
			}
			ok(
				await this.api.POST('/v1/services', {
					body: {
						component_id: part.id,
						kind: work.kind,
						performed_at: iso(time),
						product_id: work.product === undefined ? null : this.product(work.product),
						notes: i === times.length - 1 ? (work.notes ?? null) : null,
						measurements
					}
				})
			);
		}
	}

	private product(name: string): string {
		const id = this.catalog.get(name);
		if (id === undefined) {
			throw new Error(`The catalog has no ${name}`);
		}
		return id;
	}

	/**
	 * What was done to the bikes. A mix on purpose: overdue (gravel chain,
	 * hardtail sealant), soon due (road chain and sealant), worn out (hardtail
	 * chain), and the rest in good shape.
	 */
	async maintain(): Promise<void> {
		const km = (value: number): Amount => ({ metres: value * 1000 });
		const days = (value: number): Amount => ({ days: value });
		const hours = (value: number): Amount => ({ hours: value });
		const chainWear = (from: number, to: number): Wear => ({
			kind: 'chain_elongation',
			from,
			to,
			decimals: 2,
			each: 2,
			tool: 'checker_tool'
		});
		const padWear = (from: number, to: number): Wear => ({
			kind: 'pad_thickness',
			from,
			to,
			decimals: 1,
			each: 1,
			tool: 'caliper'
		});

		// Gravel: both chains get a hot wax bath when they come off and hang
		// ready; the one going on was waxed the last time it came off.
		const hotWax = 'Silca Secret Chain Blend';
		for (const [key, wear] of [
			['A', chainWear(0.15, 0.35)],
			['B', chainWear(0.15, 0.3)]
		] as const) {
			const chain = `gravel/chain-${key}`;
			const times = this.part(chain).stints.flatMap(({ to }) =>
				to === Infinity ? [] : [to + 12 * HOUR]
			);
			await this.service(chain, { ...work('wax', km(0), km(0)), times, product: hotWax, wear });
		}
		await this.service('gravel/pads_front', {
			...work('pad_check', km(310), km(480)),
			wear: padWear(1.7, 1.1)
		});
		await this.service('gravel/pads_rear', {
			...work('pad_check', km(310), km(480)),
			wear: padWear(1.6, 0.9)
		});
		await this.service('gravel/rear_wheel/tire', {
			...work('sealant_refresh', days(35), days(95)),
			product: 'Silca Ultimate Tubeless Sealant'
		});
		await this.service('gravel/front_wheel/tire', {
			...work('sealant_refresh', days(35), days(95)),
			product: 'Silca Ultimate Tubeless Sealant'
		});
		await this.service('gravel/rear_wheel', work('truing', km(900), km(3000)));
		await this.service('gravel/front_wheel', work('truing', km(900), km(3000)));
		for (const brake of ['gravel/brake_front', 'gravel/brake_rear']) {
			await this.service(brake, work('brake_bleed', days(200), days(365)));
		}

		await this.service('road/old-chain', {
			...work('wax', km(120), km(380)),
			product: 'Silca Super Secret Chain Coating',
			wear: chainWear(0.35, 0.45),
			notes: 'Close to the limit, new chain ordered.'
		});
		await this.service('road/chain', {
			...work('wax', km(345), km(380)),
			product: 'Silca Super Secret Chain Coating',
			wear: chainWear(0.05, 0.15)
		});
		for (const pads of ['road/pads_front', 'road/pads_rear']) {
			await this.service(pads, {
				...work('pad_check', km(260), km(490)),
				wear: padWear(1.6, 1.2)
			});
		}
		for (const tire of ['road/rear_wheel/tire', 'road/front_wheel/tire']) {
			await this.service(tire, {
				...work('sealant_refresh', days(78), days(90)),
				product: 'Continental RevoSealant'
			});
		}
		await this.service('road/rear_wheel', work('truing', km(700), km(3100)));
		await this.service('road/front_wheel', work('truing', km(700), km(3100)));
		for (const brake of ['road/brake_front', 'road/brake_rear']) {
			await this.service(brake, work('brake_bleed', days(330), days(365)));
		}

		await this.service('hardtail/chain', {
			...work('wax', km(90), km(210)),
			product: 'Squirt Long Lasting Dry Lube',
			wear: chainWear(0.35, 0.5),
			notes: 'Gauge drops in: time for a new chain.'
		});
		for (const pads of ['hardtail/pads_front', 'hardtail/pads_rear']) {
			await this.service(pads, {
				...work('pad_check', km(180), km(450)),
				wear: padWear(1.4, 1.1)
			});
		}
		for (const tire of ['hardtail/rear_wheel/tire', 'hardtail/front_wheel/tire']) {
			await this.service(tire, {
				...work('sealant_refresh', days(98), days(100)),
				product: 'Schwalbe Doc Blue'
			});
		}
		await this.service('hardtail/fork', work('lower_leg_service', hours(18), hours(50)));
		for (const brake of ['hardtail/brake_front', 'hardtail/brake_rear']) {
			await this.service(brake, work('brake_bleed', days(120), days(365)));
		}

		await this.service('fully/chain', {
			...work('wax', km(210), km(300)),
			product: hotWax,
			wear: chainWear(0.1, 0.25)
		});
		for (const [pads, wear] of [
			['fully/pads_front', padWear(1.5, 1.2)],
			['fully/pads_rear', padWear(1.8, 1.4)]
		] as const) {
			await this.service(pads, { ...work('pad_check', km(150), km(400)), wear });
		}
		for (const tire of ['fully/rear_wheel/tire', 'fully/front_wheel/tire']) {
			await this.service(tire, {
				...work('sealant_refresh', days(40), days(85)),
				product: "Stan's Original"
			});
		}
		await this.service('fully/fork', work('lower_leg_service', hours(43), hours(50)));
		await this.service('fully/rear_shock', work('air_can_service', hours(20), hours(50)));
		for (const brake of ['fully/brake_front', 'fully/brake_rear']) {
			await this.service(brake, work('brake_bleed', days(90), days(365)));
		}
	}

	/** The suggested rules for every part in use, counting from the first day. */
	async addRules(): Promise<void> {
		for (const [key, part] of this.parts) {
			const inUse = part.stints.at(-1)?.to === Infinity;
			if (key.startsWith('fast/') || !(inUse || key === 'gravel/chain-B')) {
				continue;
			}
			const templates = ok(
				await this.api.GET('/v1/service-rule-templates', {
					params: { query: { component_id: part.id } }
				})
			);
			for (const template of templates.items) {
				ok(
					await this.api.POST('/v1/service-rules', {
						body: {
							component_id: part.id,
							template: template.key,
							starts_at: iso(part.stints[0]?.from ?? this.morning(DAYS))
						}
					})
				);
			}
		}

		// Looked at the road pads, still fine.
		const id = this.part('road/pads_rear').id;
		const rules = ok(
			await this.api.GET('/v1/service-rules', { params: { query: { component_id: id } } })
		);
		for (const rule of rules.items.filter(({ kind }) => kind === 'pad_check')) {
			ok(
				await this.api.POST('/v1/service-rules/{id}/deferrals', {
					params: { path: { id: rule.id } },
					body: { extend_distance: 200_000, notes: 'Plenty left, seen while cleaning.' }
				})
			);
		}
	}

	/** The watch recorded part of a ride the bike computer already has. */
	async addConflict(): Promise<void> {
		const ride = this.rides.findLast(({ bike, from }) => bike === 'gravel' && from !== null);
		if (ride === undefined || ride.from === null) {
			return;
		}
		const track = gpxRide({
			name: `${ride.name} (watch)`,
			start: new Date(ride.start.getTime() + 12 * 60_000),
			minutes: Math.round((ride.elapsedTime / 60) * 0.7),
			kmh: (ride.distance / ride.elapsedTime) * 3.6,
			from: ride.from
		});
		const file = new File([track], 'watch.gpx', { type: 'application/gpx+xml' });
		const bikeId = this.part('gravel').id;
		const report = ok(
			await this.api.POST('/v1/activities/import', {
				// openapi-fetch sends FormData as is; the schema types files as strings.
				body: { files: [file] as unknown as string[], bike_id: bikeId },
				bodySerializer: () => {
					const form = new FormData();
					form.append('files', file);
					form.append('bike_id', bikeId);
					return form;
				}
			})
		);
		if (report.conflicts !== 1) {
			throw new Error(`Expected one ride to resolve: ${JSON.stringify(report)}`);
		}
	}
}

/** One of the three units a rule counts in. */
interface Amount {
	metres?: number;
	hours?: number;
	days?: number;
}

interface Wear {
	kind: Schemas['MeasurementKind'];
	/** At the first and at the last service. */
	from: number;
	to: number;
	decimals: number;
	/** Measured at every nth service. */
	each: number;
	tool: string;
}

interface Work {
	kind: Schemas['ServiceKind'];
	since: Amount;
	every: Amount;
	/** Instead of `since` and `every`. */
	times?: number[];
	product?: string;
	wear?: Wear;
	notes?: string;
}

const work = (kind: Work['kind'], since: Amount, every: Amount): Work => ({ kind, since, every });

function findPart(parts: Part[], path: string): Part {
	const [slot, ...rest] = path.split('/');
	const part = parts.find((candidate) => candidate.slot === slot);
	if (part === undefined) {
		throw new Error(`No part at ${path}`);
	}
	return rest.length === 0 ? part : findPart(part.parts ?? [], rest.join('/'));
}

async function readCatalog(api: Api): Promise<Map<string, string>> {
	const ids = new Map<string, string>();
	let cursor: string | undefined;
	do {
		const page = ok(
			await api.GET('/v1/catalog/items', {
				params: { query: { limit: 200, ...(cursor === undefined ? {} : { cursor }) } }
			})
		);
		for (const item of page.items) {
			ids.set(`${item.brand} ${item.model}`, item.id);
		}
		cursor = page.next_cursor ?? undefined;
	} while (cursor !== undefined);
	return ids;
}
