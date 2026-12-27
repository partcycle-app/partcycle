import type { components } from '#lib/api/schema.js';
import { drawnAs, type PartOnBike } from '#lib/parts/drawn.js';
import {
	groupBySlot,
	type GroupKey,
	groupLabels,
	groupOrder,
	partLabel
} from '#lib/parts/labels.js';
import { placesOf } from '#lib/parts/places.js';
import {
	byLeft,
	type FreeSlot,
	type PartGroup,
	type PartRow,
	rowBuilder
} from '#lib/parts/rows.js';
import { stockFor } from '#lib/parts/stock.js';
import { rank, type Status, worst } from '#lib/service/status.js';
import type { UnitSystem } from '#lib/shared/format.js';

type Bike = components['schemas']['Bike'];
type BikeDetail = components['schemas']['BikeDetail'];
type Component = components['schemas']['Component'];
type ComponentNode = components['schemas']['ComponentNode'];
type ComponentType = components['schemas']['ComponentType'];
type ComponentTypeEntry = components['schemas']['ComponentTypeEntry'];
type RuleTemplate = components['schemas']['RuleTemplate'];
type ServiceRule = components['schemas']['ServiceRule'];

export interface BikeOverview {
	groups: PartGroup[];
	/** What the drawing can light up. */
	drawn: PartOnBike[];
	/** The most urgent due part, for the due card. */
	next: PartRow | null;
	parts: number;
}

/**
 * Builds the bike overview: the part tree in groups (urgent groups first,
 * urgent parts first within a group) and where the drawing shows each part.
 * `rules` may contain rules of other bikes; they are ignored. `types` says
 * which slots there are, so the ones without a part can be offered,
 * `templates` which rules, so parts without one can get it.
 */
export function buildOverview(
	bike: BikeDetail,
	rules: ServiceRule[],
	units: UnitSystem,
	now: Date,
	types: ComponentTypeEntry[] = [],
	templates: RuleTemplate[] = []
): BikeOverview {
	const { row, hasRules } = rowBuilder(rules, units, now, templates);

	const rowsByGroup = new Map<GroupKey, PartRow[]>();
	const drawn: PartOnBike[] = [];
	const freeByGroup = new Map<GroupKey, FreeSlot[]>();
	let parts = 0;

	/** Notes the slots of a parent that have no part; `key` is the parent's group. */
	function addFree(
		parent: string,
		parentType: ComponentType,
		mounted: ComponentNode[],
		key: GroupKey | null
	): void {
		for (const slot of types.find((type) => type.key === parentType)?.slots ?? []) {
			const fitsBike =
				slot.bike_types === null ||
				slot.bike_types === undefined ||
				slot.bike_types.some((type) => type === bike.bike_type);
			if (
				!fitsBike ||
				// Few riders track wheel bearings one by one, so a missing one is no gap.
				slot.component_type === 'bearing' ||
				mounted.some((node) => node.mount?.slot === slot.key)
			) {
				continue;
			}
			const rigid = bike.bike_type !== 'hardtail' && bike.bike_type !== 'full_suspension';
			const own =
				slot.key === 'fork' && rigid ? 'frame' : (groupBySlot[slot.key] ?? key ?? 'frame');
			const list = freeByGroup.get(own) ?? [];
			list.push({
				parent,
				slot: slot.key,
				type: slot.component_type,
				label: partLabel(slot.component_type, slot.key)
			});
			freeByGroup.set(own, list);
		}
	}

	/**
	 * Adds a part to group `key`, and what is on it to the same group unless
	 * its slot has a group of its own.
	 */
	function add(node: ComponentNode, key: GroupKey): PartRow {
		const slot = node.mount?.slot ?? null;
		const own = row(node.id, node.name, node.type, slot, node.usage.distance, node.serviceable);
		const rows = rowsByGroup.get(key) ?? [];
		rows.push(own);
		rowsByGroup.set(key, rows);
		parts += 1;
		const side = key === 'front_wheel' ? 'front' : key === 'rear_wheel' ? 'rear' : null;
		const place = drawnAs(node.type, slot, side);
		if (place !== null) {
			drawn.push({ id: node.id, drawn: place, status: own.status });
		}
		addFree(node.id, node.type, node.components, key);
		for (const child of node.components) {
			add(child, groupBySlot[child.mount?.slot ?? ''] ?? key);
		}
		return own;
	}

	addFree(bike.id, 'bike', bike.components, null);
	for (const node of bike.components) {
		const slot = node.mount?.slot ?? '';
		// Parts without maintenance (a rigid fork) belong to the frame.
		const key = node.serviceable ? (groupBySlot[slot] ?? 'frame') : 'frame';
		add(node, key);
	}

	// Rules on the bike itself (e.g. cleaning it) sit in the frame group.
	if (hasRules(bike.id)) {
		const rows = rowsByGroup.get('frame') ?? [];
		rows.unshift(row(bike.id, 'Frame', 'bike', null, bike.usage.distance));
		rowsByGroup.set('frame', rows);
	}

	const groups: PartGroup[] = [];
	for (const key of groupOrder) {
		const rows = rowsByGroup.get(key) ?? [];
		const free = freeByGroup.get(key) ?? [];
		if (rows.length + free.length === 0) {
			continue;
		}
		const indexed = rows.map((r, i) => ({ r, i }));
		indexed.sort((a, b) => rank[b.r.status] - rank[a.r.status] || a.i - b.i);
		const sorted = indexed.map(({ r }) => r);
		const due = rows.filter((r) => r.status === 'due').length;
		const soon = rows.filter((r) => r.status === 'soon').length;
		const status = rows.reduce<Status>((acc, r) => worst(acc, r.status), 'ok');
		const count = [
			rows.length === 0 ? '' : `${String(rows.length)} ${rows.length === 1 ? 'part' : 'parts'}`,
			free.length === 0 ? '' : `${String(free.length)} free`
		]
			.filter(Boolean)
			.join(', ');
		const first = byLeft(rows)[0];
		const without = rows.filter((r) => r.suggested.length > 0).length;
		const group: PartGroup = {
			key,
			label: groupLabels[key],
			count,
			summary: [first?.name, count, without === 0 ? '' : `${String(without)} without a reminder`]
				.filter(Boolean)
				.join(', '),
			value: due === 0 ? (first?.value ?? null) : due === 1 ? 'Due' : `${String(due)} due`,
			left: first?.left ?? null,
			rows: sorted,
			free,
			status,
			due,
			soon,
			open: status !== 'ok'
		};
		groups.push(group);
	}

	const order = new Map(groupOrder.map((key, i) => [key, i]));
	groups.sort(
		(a, b) => rank[b.status] - rank[a.status] || (order.get(a.key) ?? 0) - (order.get(b.key) ?? 0)
	);

	const next = byLeft(groups.flatMap((g) => g.rows).filter((r) => r.status === 'due'))[0] ?? null;

	return { groups, drawn, next, parts };
}

/** A part in the garage's list of what comes up next. */
export interface NextRow extends PartRow {
	bikeId: string | null;
	/** Parts of the same type in stock, for a part to replace soon; else `null`. */
	spares: number | null;
}

/**
 * Every part with rules on any bike, what comes up first on top. A part in
 * stock is only listed while it needs attention.
 */
export function buildNextUp(
	bikes: Bike[],
	parts: Component[],
	rules: ServiceRule[],
	units: UnitSystem,
	now: Date
): NextRow[] {
	const { row, hasRules } = rowBuilder(rules, units, now);
	const placeOf = placesOf(bikes, parts);
	const rows: NextRow[] = [];
	for (const part of parts) {
		if (!hasRules(part.id)) {
			continue;
		}
		const { bike } = placeOf(part.id);
		const slot = part.mount?.slot ?? null;
		const own = row(part.id, part.name, part.type, slot, part.usage.distance, part.serviceable);
		if (bike === null && own.status === 'ok') {
			continue;
		}
		const replace = own.status !== 'ok' && own.task?.action.sheet === 'swap';
		rows.push({
			...own,
			bike: bike?.name ?? null,
			bikeId: bike?.id ?? null,
			mounted: (part.mount ?? null) !== null,
			mountable: (part.mount ?? null) === null,
			spares: replace ? stockFor(part, parts).length : null
		});
	}
	for (const bike of bikes) {
		if (hasRules(bike.id)) {
			const own = row(bike.id, 'Frame', 'bike', null, bike.usage.distance);
			rows.push({ ...own, bike: bike.name, bikeId: bike.id, spares: null });
		}
	}
	return byLeft(rows);
}
