import type { components } from '#lib/api/schema.js';
import { drawnAs, type PartOnBike } from '#lib/parts/drawn.js';
import { placesOf } from '#lib/parts/places.js';
import {
	rank,
	ruleAction,
	ruleDetail,
	shareLeft,
	type Status,
	statusOf,
	type TaskAction,
	taskAction,
	taskTitle
} from '#lib/service/status.js';
import { formatDistance, type UnitSystem } from '#lib/shared/format.js';

type Bike = components['schemas']['Bike'];
type BikeType = components['schemas']['BikeType'];
type Component = components['schemas']['Component'];
type ComponentType = components['schemas']['ComponentType'];
type ServiceRule = components['schemas']['ServiceRule'];

export interface Task {
	ruleId: string;
	/** The part, or the bike itself for its own rules. */
	id: string;
	isBike: boolean;
	type: ComponentType;
	/** "Wax Chain B" */
	title: string;
	/** "Chain B"; the title for a rule on the bike itself. */
	name: string;
	/** "Wax, Grinder" */
	note: string;
	bikeName: string | null;
	/** "10 km over", "300 km left", "3 days left" */
	value: string;
	/** Share of the interval that is left, 0 to 1. */
	left: number;
	status: Exclude<Status, 'ok'>;
	progress: number;
	action: TaskAction;
}

export interface BikeSummary {
	id: string;
	name: string;
	type: BikeType | null;
	distance: string;
	due: number;
	soon: number;
	status: Status;
	/** Has rules at all, so "nothing due" means something. */
	tracked: boolean;
	/** The due parts, for the drawing. */
	drawn: PartOnBike[];
}

export interface Garage {
	tasks: Task[];
	bikes: BikeSummary[];
}

/**
 * Joins bikes, components and service rules into what the garage shows: the
 * rules that need attention (most urgent first) and per bike its task count
 * and worst status. Components are attributed to the bike at the top of their
 * mount tree.
 */
export function buildGarage(
	bikes: Bike[],
	parts: Component[],
	rules: ServiceRule[],
	units: UnitSystem,
	now: Date
): Garage {
	const bikeById = new Map(bikes.map((bike) => [bike.id, bike]));
	const partById = new Map(parts.map((part) => [part.id, part]));

	const placeOf = placesOf(bikes, parts);

	const tasks: Task[] = [];
	const perBike = new Map<string, { due: number; soon: number; drawn: Map<string, PartOnBike> }>(
		bikes.map((bike) => [bike.id, { due: 0, soon: 0, drawn: new Map() }])
	);
	const tracked = new Set<string>();
	for (const rule of rules) {
		// Rules of retired parts and bikes stay, in case they come back.
		if (!partById.has(rule.component_id) && !bikeById.has(rule.component_id)) {
			continue;
		}
		const status = statusOf(rule);
		const { bike, side } = placeOf(rule.component_id);
		if (bike !== null) {
			tracked.add(bike.id);
		}
		if (status === 'ok') {
			continue;
		}
		const id = rule.component_id;
		const part = partById.get(id);
		const summary = bike === null ? undefined : perBike.get(bike.id);
		if (summary !== undefined) {
			summary[status] += 1;
			const drawn = part && drawnAs(part.type, part.mount?.slot ?? null, side);
			if (status === 'due' && drawn !== undefined && drawn !== null) {
				summary.drawn.set(id, { id, drawn, status });
			}
		}
		const title = taskTitle(rule.kind, part?.name ?? null);
		tasks.push({
			ruleId: rule.id,
			id,
			isBike: bikeById.has(id),
			type: part?.type ?? 'bike',
			title,
			name: part?.name ?? title,
			note: [part === undefined ? null : ruleAction(rule.kind), bike?.name]
				.filter(Boolean)
				.join(', '),
			bikeName: bike?.name ?? null,
			value: ruleDetail(rule, units, now),
			left: shareLeft(rule),
			status,
			progress: rule.status.progress,
			action: taskAction(rule)
		});
	}
	tasks.sort((a, b) => rank[b.status] - rank[a.status] || b.progress - a.progress);

	return {
		tasks,
		bikes: bikes.map((bike) => {
			const { due, soon, drawn } = perBike.get(bike.id) ?? { due: 0, soon: 0, drawn: new Map() };
			return {
				id: bike.id,
				name: bike.name,
				type: bike.bike_type ?? null,
				distance: formatDistance(bike.usage.distance, units),
				due,
				soon,
				status: due > 0 ? 'due' : soon > 0 ? 'soon' : 'ok',
				tracked: tracked.has(bike.id),
				drawn: [...drawn.values()]
			};
		})
	};
}
