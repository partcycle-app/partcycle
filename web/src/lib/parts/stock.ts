import type { components } from '#lib/api/schema.js';
import { formatDistance, formatShortDate, type UnitSystem } from '#lib/shared/format.js';
import { placesOf } from './places.js';
import { type PartRow, rowBuilder } from './rows.js';

type Bike = components['schemas']['Bike'];
type Component = components['schemas']['Component'];
type ComponentType = components['schemas']['ComponentType'];
type RuleTemplate = components['schemas']['RuleTemplate'];
type ServiceRule = components['schemas']['ServiceRule'];

/** Where a part is, as the parts page splits them. */
export const places = ['stock', 'mounted', 'retired'] as const;

export type Place = (typeof places)[number];

export interface StockRow extends PartRow {
	/** Below the name: the bike it is on, its make, when it was retired. */
	about: string;
	/** "2,210 km ridden", "New" */
	ridden: string;
}

export interface StockGroup {
	key: string;
	label: string;
	rows: StockRow[];
}

const kinds: { key: string; label: string; types: ComponentType[] }[] = [
	{ key: 'chains', label: 'Chains', types: ['chain'] },
	{ key: 'drivetrain', label: 'Drivetrain', types: ['cassette', 'freehub'] },
	{ key: 'brakes', label: 'Brakes', types: ['brake', 'pads', 'rotor'] },
	{ key: 'tires', label: 'Tires', types: ['tire'] },
	{ key: 'wheels', label: 'Wheels', types: ['front_wheel', 'rear_wheel'] },
	{ key: 'suspension', label: 'Suspension', types: ['fork', 'rear_shock'] },
	{ key: 'bearings', label: 'Bearings', types: ['bearing', 'bottom_bracket', 'headset'] }
];

/** All parts by where they are and what they are; `bikes` with the retired ones. */
export function buildStock(
	bikes: Bike[],
	parts: Component[],
	rules: ServiceRule[],
	units: UnitSystem,
	now: Date,
	templates: RuleTemplate[] = []
): Record<Place, StockGroup[]> {
	const { row } = rowBuilder(rules, units, now, templates);
	const placeOf = placesOf(bikes, parts);
	const nameById = new Map(parts.map((part) => [part.id, part.name]));

	const rowsOf: Record<Place, StockRow[]> = { stock: [], mounted: [], retired: [] };
	for (const part of parts) {
		const { bike } = placeOf(part.id);
		const retiredAt = part.retired_at ?? null;
		const mount = part.mount ?? null;
		const place: Place = retiredAt !== null ? 'retired' : bike === null ? 'stock' : 'mounted';
		const own = row(
			part.id,
			part.name,
			part.type,
			mount?.slot ?? null,
			part.usage.distance,
			part.serviceable && retiredAt === null
		);
		const make = [part.brand, part.model].filter(Boolean).join(' ');
		// A tire on a wheel in stock: say which wheel.
		const label = make === '' || make === part.name ? own.label : make;
		const on = bike === null ? mount && nameById.get(mount.parent_id) : bike.name;
		rowsOf[place].push({
			...own,
			...(retiredAt === null
				? {}
				: { status: 'ok' as const, left: null, next: null, remaining: null, task: null }),
			bike: bike?.name ?? null,
			mounted: mount !== null,
			mountable: mount === null && retiredAt === null,
			about: [
				on ? `On ${on}` : '',
				on && label === own.label ? label.toLowerCase() : label,
				retiredAt === null ? '' : `retired ${formatShortDate(new Date(retiredAt), now)}`
			]
				.filter(Boolean)
				.join(', '),
			ridden:
				part.usage.distance === 0 ? 'New' : `${formatDistance(part.usage.distance, units)} ridden`
		});
	}

	const byName = new Intl.Collator('en', { numeric: true });
	const grouped = (rows: StockRow[]): StockGroup[] =>
		kinds.flatMap(({ key, label, types }) => {
			const own = rows
				.filter((r) => types.some((type) => type === r.type))
				.sort((a, b) => byName.compare(a.name, b.name));
			return own.length === 0 ? [] : [{ key, label, rows: own }];
		});
	return {
		stock: grouped(rowsOf.stock),
		mounted: grouped(rowsOf.mounted),
		retired: grouped(rowsOf.retired)
	};
}

/**
 * Parts in stock that could take this part's place: same type, not mounted,
 * not retired, the one ridden least first.
 */
export function stockFor(part: Pick<Component, 'id' | 'type'>, parts: Component[]): Component[] {
	return parts
		.filter(
			(p) =>
				p.id !== part.id &&
				p.type === part.type &&
				(p.mount === null || p.mount === undefined) &&
				(p.retired_at === null || p.retired_at === undefined)
		)
		.sort((a, b) => a.usage.distance - b.usage.distance);
}
