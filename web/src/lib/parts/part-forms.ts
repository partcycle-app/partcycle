import { api, problemOf } from '#lib/api/client.js';
import { allPages } from '#lib/api/pages.js';
import type { components } from '#lib/api/schema.js';
import {
	lastWaxing,
	loadProducts,
	type ProductChoice,
	type ProductKind
} from '#lib/service/products.js';
import { byUrgency, ruleAction, ruleDetail, statusOf } from '#lib/service/status.js';
import {
	active,
	loadBikes,
	loadCatalog,
	loadComponentTypes,
	loadGenericBuilds,
	loadParts,
	loadRules
} from '#lib/shared/data.js';
import { formatDistance, type UnitSystem } from '#lib/shared/format.js';
import { drawnAs, type PartOnBike } from './drawn.js';
import { partLabel, typeLabel } from './labels.js';
import { mountPlaces } from './mounting.js';
import type { PaneForm, PartAction } from './part-action.js';
import { genericNames } from './part-name.js';
import { loadOwnTemplates, openKinds, PartLoadError } from './part-page.js';
import { buildSubtree, type SubtreeRow } from './rows.js';
import { stockFor } from './stock.js';

type Schemas = components['schemas'];
type Bike = Schemas['Bike'];
type CatalogItem = Schemas['CatalogItem'];
type Component = Schemas['Component'];
type ComponentDetail = Schemas['ComponentDetail'];
type ComponentType = Schemas['ComponentType'];
type ComponentTypeEntry = Schemas['ComponentTypeEntry'];
type ServiceRule = Schemas['ServiceRule'];

type Fetch = typeof globalThis.fetch;

/** The units of the user. Only asked for by the forms that need them. */
type Units = () => UnitSystem | Promise<UnitSystem>;

/** What a form is about: a part, or the bike itself for its own rules. */
export interface FormSubject {
	id: string;
	name: string;
	type: ComponentType | 'bike';
	isBike: boolean;
	usage: Component['usage'];
	wear: ComponentDetail['wear'];
	mount: NonNullable<Component['mount']> | null;
}

/** What every form has: its subject, and the bike behind it. */
interface FormBase {
	subject: FormSubject;
	/** The bike it sits on, through wheels and the like. */
	bike: { id: string; name: string; type: NonNullable<Bike['bike_type']> } | null;
	/** Lit in the drawing behind the sheet while it is due. */
	drawn: PartOnBike[];
	/** Its own rules. */
	rules: ServiceRule[];
}

/** A part with the lists that say where it is. */
interface LoadedPart {
	base: FormBase;
	part: ComponentDetail;
	/** The parts it hangs on, from its own spot up to the bike. */
	holders: Component[];
	/** The bikes and parts in use, and all rules. */
	bikes: Bike[];
	parts: Component[];
	rules: ServiceRule[];
}

/** What the form for editing a part starts from. */
export interface PartEdit {
	brand: string | null;
	model: string | null;
	/** Metres and seconds ridden before the first ride here. */
	initial: { distance: number; movingTime: number };
	/** What it is called without a name of its own, see `genericNames`. */
	generic: string[];
	/** Models to suggest. */
	catalog: CatalogItem[];
	/** Of the parts it hangs on, the one mounted last: an older part was on the bike before it. */
	parent: { name: string; at: string } | null;
	/** Parts on it went on together with it: a new day counts for them too. */
	carries: boolean;
}

/** The parts that `part` hangs on, from its own spot up to the bike (a tire: its wheel). */
function holdersOf(part: Pick<Component, 'mount'>, parts: Component[]): Component[] {
	const byId = new Map(parts.map((p) => [p.id, p]));
	const holders: Component[] = [];
	let holder = byId.get(part.mount?.parent_id ?? '');
	while (holder !== undefined && holders.length < 16) {
		holders.push(holder);
		holder = byId.get(holder.mount?.parent_id ?? '');
	}
	return holders;
}

/** Throws `PartLoadError`. */
async function loadPart(fetch: Fetch, id: string): Promise<LoadedPart> {
	const [answer, rules, bikes, parts] = await Promise.all([
		api.GET('/v1/components/{id}', { fetch, params: { path: { id } } }),
		loadRules(fetch),
		loadBikes(fetch).then(active),
		loadParts(fetch).then(active)
	]);
	if (answer.data === undefined) {
		const problem = problemOf(answer);
		throw new PartLoadError(problem.status, problem.detail ?? problem.title);
	}
	const part = answer.data;
	const mount = part.mount;
	const own = rules.filter((r) => r.component_id === id);
	const holders = holdersOf(part, parts);
	const top = holders.at(-1)?.mount ?? mount;
	const bike = bikes.find((b) => b.id === top?.parent_id);
	const wheel = holders
		.map((holder) => holder.mount?.slot)
		.findLast((slot) => slot === 'front_wheel' || slot === 'rear_wheel');
	const side = wheel === undefined ? null : wheel === 'front_wheel' ? 'front' : 'rear';
	const place = drawnAs(part.type, mount?.slot ?? null, side);
	return {
		part,
		holders,
		bikes,
		parts,
		rules,
		base: {
			subject: {
				id: part.id,
				name: part.name,
				type: part.type,
				isBike: false,
				usage: part.usage,
				wear: part.wear,
				mount
			},
			bike:
				bike === undefined
					? null
					: { id: bike.id, name: bike.name, type: bike.bike_type ?? 'gravel' },
			drawn:
				place !== null && own.some((r) => r.status.due)
					? [{ id: part.id, drawn: place, status: 'due' }]
					: [],
			rules: own
		}
	};
}

/** Which services fit a part, and what is measured on it. */
function servicesOf(
	types: ComponentTypeEntry[],
	part: { type: ComponentType; subtype?: Schemas['Subtype'] | null }
) {
	const type = types.find((t) => t.key === part.type);
	// A subtype may differ from its type (a rigid fork: replace only).
	const override = type?.subtype_overrides.find((o) => o.subtype === part.subtype);
	return {
		service_kinds: override?.service_kinds ?? type?.service_kinds ?? [],
		measurement: type?.measurement ?? null,
		measure_alone: type?.measure_alone ?? false
	};
}

async function loadChoice(fetch: Fetch, id: string, kind: ProductKind): Promise<ProductChoice> {
	const [catalog, services] = await Promise.all([
		loadProducts(fetch, kind),
		allPages((cursor) =>
			api.GET('/v1/components/{id}/services', {
				fetch,
				params: { path: { id }, query: { limit: 200, cursor } }
			})
		)
	]);
	// Newest first; a service without a product says nothing about it.
	const last = services.find((s) => s.kind === kind && typeof s.product_id === 'string');
	return {
		kind,
		catalog,
		last: last?.product_id ?? null,
		waxed: kind === 'wax' ? lastWaxing(services, catalog) : null
	};
}

/** The waxes or sealants to choose from, `null` for a part that takes neither. */
async function choiceFor(fetch: Fetch, id: string): Promise<ProductChoice | null> {
	// The lists say what kind of part it is, mostly before the part itself is here.
	const [parts, types] = await Promise.all([loadParts(fetch), loadComponentTypes(fetch)]);
	const part = parts.find((p) => p.id === id);
	const services = part === undefined ? [] : servicesOf(types, part).service_kinds;
	const kind = (['wax', 'sealant_refresh'] as const).find((k) => services.includes(k));
	return kind === undefined ? null : loadChoice(fetch, id, kind);
}

/** Log service or push back, for a part. */
async function loadServiceForm(fetch: Fetch, id: string) {
	const [{ base, part, parts }, types, products] = await Promise.all([
		loadPart(fetch, id),
		loadComponentTypes(fetch),
		choiceFor(fetch, id)
	]);
	if (!part.serviceable) {
		// Nothing to service (a rigid fork); swapping and unmounting still work.
		throw new PartLoadError(404, 'This part has nothing to service');
	}
	return {
		...base,
		componentType: servicesOf(types, part),
		stock: stockFor(part, parts),
		products
	};
}

/** The same for the bike itself, which has rules, too (cleaning it). `null` if there is no such bike. */
async function loadBikeServiceForm(
	fetch: Fetch,
	id: string
): Promise<Awaited<ReturnType<typeof loadServiceForm>> | null> {
	const [bikes, rules, types] = await Promise.all([
		loadBikes(fetch).then(active),
		loadRules(fetch),
		loadComponentTypes(fetch)
	]);
	const bike = bikes.find((b) => b.id === id);
	if (bike === undefined) {
		return null;
	}
	const { name, usage } = bike;
	return {
		subject: { id, name, type: 'bike', isBike: true, usage, wear: [], mount: null },
		bike: { id, name, type: bike.bike_type ?? 'gravel' },
		drawn: [],
		rules: rules.filter((r) => r.component_id === id),
		componentType: servicesOf(types, { type: 'bike' }),
		stock: [],
		products: null
	};
}

async function loadSwapForm(fetch: Fetch, id: string) {
	const { base, part, parts } = await loadPart(fetch, id);
	return { ...base, stock: stockFor(part, parts) };
}

async function loadMountForm(fetch: Fetch, id: string) {
	const [{ base, part, bikes, parts }, types] = await Promise.all([
		loadPart(fetch, id),
		loadComponentTypes(fetch)
	]);
	return { ...base, places: mountPlaces(part.type, bikes, parts, types) };
}

/** Unmount or retire: the parts on it go with it. */
async function loadTakeOffForm(
	fetch: Fetch,
	id: string,
	units: Units
): Promise<FormBase & { children: SubtreeRow[] }> {
	const [{ base, parts, rules }, system] = await Promise.all([loadPart(fetch, id), units()]);
	return { ...base, children: buildSubtree(id, parts, rules, system, new Date()) };
}

async function loadDeleteForm(fetch: Fetch, id: string, units: Units) {
	const [{ base, part, parts, rules }, system] = await Promise.all([loadPart(fetch, id), units()]);
	return {
		...base,
		children: buildSubtree(id, parts, rules, system, new Date()),
		// Something would be lost with it.
		used:
			part.usage.distance > 0 ||
			// Listed for its limit alone, too: only a measurement counts.
			part.wear.some((wear) => wear.latest !== null) ||
			base.rules.some((r) => r.status.last_service_id !== null),
		retired: part.retired_at !== null
	};
}

/** Sets up a reminder: the services that have none yet, and the intervals for them. */
async function loadRemindForm(fetch: Fetch, id: string) {
	const [{ base, part }, types, templates] = await Promise.all([
		loadPart(fetch, id),
		loadComponentTypes(fetch),
		loadOwnTemplates(fetch, id)
	]);
	const kinds = openKinds(part, types, base.rules);
	if (kinds.length === 0) {
		throw new PartLoadError(404, 'There is nothing more to remind you of on this part');
	}
	return { ...base, kinds, templates, types };
}

async function loadEditForm(fetch: Fetch, id: string): Promise<FormBase & { edit: PartEdit }> {
	const [{ base, part, holders, parts }, catalog, builds] = await Promise.all([
		loadPart(fetch, id),
		loadCatalog(fetch),
		loadGenericBuilds(fetch)
	]);
	let parent: PartEdit['parent'] = null;
	for (const { type, mount } of holders) {
		const at = mount?.mounted_at;
		if (at !== undefined && (parent === null || Date.parse(at) > Date.parse(parent.at))) {
			parent = { name: typeLabel(type).toLowerCase(), at };
		}
	}
	return {
		...base,
		edit: {
			brand: part.brand,
			model: part.model,
			generic: genericNames(part, builds),
			initial: { distance: part.initial_distance, movingTime: part.initial_moving_time },
			catalog: catalog.filter((item) => item.type === part.type),
			parent,
			carries: parts.some(
				({ mount }) =>
					mount?.parent_id === part.id &&
					mount.mounted_at === part.mount?.mounted_at &&
					mount.on_bike_since === null
			)
		}
	};
}

/** What `form` needs to know. Throws `PartLoadError`. */
export async function loadPartForm(
	fetch: Fetch,
	{ id, action, kind, pushBack = false, isBike = false }: PaneForm,
	units: Units
) {
	if (isBike && action !== 'service') {
		throw new PartLoadError(404, 'Bike not found');
	}
	switch (action) {
		case 'service': {
			const chosen = { action, kind, pushBack };
			if (isBike) {
				const data = await loadBikeServiceForm(fetch, id);
				if (data === null) {
					throw new PartLoadError(404, 'Bike not found');
				}
				return { ...chosen, ...data };
			}
			try {
				return { ...chosen, ...(await loadServiceForm(fetch, id)) };
			} catch (e) {
				// A link that does not say that it is about a bike.
				const data =
					e instanceof PartLoadError && e.status === 404
						? await loadBikeServiceForm(fetch, id)
						: null;
				if (data === null) {
					throw e;
				}
				return { ...chosen, ...data };
			}
		}
		case 'swap':
			return { action, ...(await loadSwapForm(fetch, id)) };
		case 'mount':
			return { action, ...(await loadMountForm(fetch, id)) };
		case 'unmount':
		case 'retire':
			return { action, ...(await loadTakeOffForm(fetch, id, units)) };
		case 'delete':
			return { action, ...(await loadDeleteForm(fetch, id, units)) };
		case 'edit':
			return { action, ...(await loadEditForm(fetch, id)) };
		case 'remind':
			return { action, kind, ...(await loadRemindForm(fetch, id)) };
	}
}

export type PartFormData = Awaited<ReturnType<typeof loadPartForm>>;

const labels: Record<PartAction, string> = {
	service: 'Log service for',
	swap: 'Swap',
	unmount: 'Unmount',
	mount: 'Mount',
	retire: 'Retire',
	delete: 'Delete',
	edit: 'Edit',
	remind: 'Set up reminder for'
};

/** What a form is about on two lines: the most urgent rule, else the distance. */
export function actionHeading(
	{ action, subject, rules }: Pick<PartFormData, 'action' | 'subject' | 'rules'>,
	units: UnitSystem,
	now: Date
): { title: string; subtitle: string; label: string } {
	const urgent = rules.filter((rule) => statusOf(rule) !== 'ok').sort(byUrgency)[0];
	const ridden = `${formatDistance(subject.usage.distance, units)} ridden`;
	const left = urgent === undefined ? null : ruleDetail(urgent, units, now);
	const place = partLabel(subject.type, subject.mount?.slot ?? null).toLowerCase();
	const label = `${labels[action]} ${subject.name}`;
	switch (action) {
		case 'service':
			return {
				label,
				title: subject.name,
				subtitle: urgent === undefined ? ridden : `${ruleAction(urgent.kind)}: ${left ?? ''}`
			};
		case 'swap':
			return { label, title: `Swap ${place}`, subtitle: `${subject.name}, ${left ?? ridden}` };
		case 'mount':
			return { label, title: label, subtitle: [typeLabel(subject.type), ridden].join(', ') };
		case 'retire':
			return { label, title: `Retire ${place}`, subtitle: `${subject.name}, ${ridden}` };
		case 'delete':
			return { label, title: `Delete ${place}`, subtitle: `${subject.name}, ${ridden}` };
		case 'edit':
			return { label, title: `Edit ${place}`, subtitle: `${subject.name}, ${ridden}` };
		case 'remind':
			return { label, title: 'Set up reminder', subtitle: subject.name };
		case 'unmount':
			return { label, title: `Unmount ${place}`, subtitle: `${subject.name}, ${ridden}` };
	}
}
