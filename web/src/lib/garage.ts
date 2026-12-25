import type { components } from './api/schema';
import { drawnAs, type PartOnBike, type WheelSide } from './drawn';
import { daysBetween, formatDistance, formatHours, type UnitSystem } from './format';

type Bike = components['schemas']['Bike'];
type BikeType = components['schemas']['BikeType'];
type Component = components['schemas']['Component'];
type ComponentType = components['schemas']['ComponentType'];
type ServiceKind = components['schemas']['ServiceKind'];
type ServiceRule = components['schemas']['ServiceRule'];

export type Status = 'ok' | 'soon' | 'due';

/** Anything with a rule's status: the rule now, or as it was at a ride. */
export type WithStatus = Pick<ServiceRule, 'status'>;

/** Share of an interval from which a rule shows as "Soon" (docs/design-system.md). */
export const soonFrom = 0.8;

/** What a rule asks to record, and the sheet it opens. */
export interface TaskAction {
	/** "Log wax", "Measure", "Swap part" */
	label: string;
	sheet: 'service' | 'swap';
	/** Preselected on the service sheet. */
	kind: ServiceKind | 'measure' | null;
}

export interface Task {
	ruleId: string;
	/** The part, or the bike itself for rules like bleeding the brakes. */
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
 * Task titles per service kind. `{part}` is the component's name; rules on a
 * bike itself have no part (the bike's name is in the detail line).
 */
const titles: Record<ServiceKind, string> = {
	wax: 'Wax {part}',
	lube: 'Lube {part}',
	clean: 'Clean {part}',
	sealant_refresh: 'Top up sealant in {part}',
	brake_bleed: 'Bleed brakes',
	pad_check: 'Pad check {part}',
	check: 'Check {part}',
	replace: 'Replace {part}',
	truing: 'Truing {part}',
	hub_service: 'Hub service {part}',
	freehub_service: 'Freehub service {part}',
	overhaul: 'Overhaul {part}',
	lower_leg_service: 'Service lower legs of {part}',
	air_can_service: 'Service air can of {part}',
	damper_service: 'Full service {part}'
};

export function taskTitle(kind: ServiceKind, part: string | null): string {
	const template = titles[kind];
	if (part === null) {
		return template.replace(/\s*((in|of) )?\{part\}/, '');
	}
	return template.replace('{part}', part);
}

export function statusOf(rule: WithStatus): Status {
	if (rule.status.due) {
		return 'due';
	}
	return rule.status.progress >= soonFrom ? 'soon' : 'ok';
}

const rank: Record<Status, number> = { ok: 0, soon: 1, due: 2 };

export function worst(a: Status, b: Status): Status {
	return rank[a] >= rank[b] ? a : b;
}

/** What a rule asks for, short: "Wax", "Top up sealant", "Bleed brakes". */
export function ruleAction(kind: ServiceKind): string {
	return taskTitle(kind, null);
}

/** Buttons say what they record. */
export const logLabels: Record<Exclude<ServiceKind, 'replace'> | 'measure', string> = {
	wax: 'Log wax',
	lube: 'Log lube',
	clean: 'Log cleaning',
	sealant_refresh: 'Log sealant',
	brake_bleed: 'Log bleed',
	pad_check: 'Log check',
	check: 'Log check',
	truing: 'Log truing',
	hub_service: 'Log service',
	freehub_service: 'Log service',
	overhaul: 'Log overhaul',
	lower_leg_service: 'Log service',
	air_can_service: 'Log service',
	damper_service: 'Log service',
	measure: 'Log measurement'
};

/** Measuring settles some rules (chain, rotor), a new part others, a service the rest. */
export function taskAction(
	rule: Pick<ServiceRule, 'kind' | 'deferral' | 'measured_by'>
): TaskAction {
	if (
		rule.deferral === 'measure_instead' &&
		rule.measured_by !== null &&
		rule.measured_by !== undefined
	) {
		return { label: 'Measure', sheet: 'service', kind: 'measure' };
	}
	return rule.kind === 'replace'
		? { label: 'Swap part', sheet: 'swap', kind: null }
		: { label: logLabels[rule.kind], sheet: 'service', kind: rule.kind };
}

/** Share of the rule's interval that is left, 0 to 1. */
export function shareLeft(rule: WithStatus): number {
	return Math.min(Math.max(1 - rule.status.progress, 0), 1);
}

function days(count: number): string {
	return `${String(count)} ${count === 1 ? 'day' : 'days'}`;
}

/** What is left or over on the interval that comes due first. */
export function ruleDetail(rule: WithStatus, units: UnitSystem, now: Date): string {
	const {
		remaining_distance: distance,
		remaining_moving_time: time,
		due_by: dueBy,
		limiting
	} = rule.status;
	const say = (left: number, text: string): string =>
		left > 0 ? `${text} left` : text.startsWith('0 ') ? 'due now' : `${text} over`;
	if (limiting === 'distance' && distance !== null && distance !== undefined) {
		return say(distance, formatDistance(Math.abs(distance), units));
	}
	if (limiting === 'moving_time' && time !== null && time !== undefined) {
		return say(time, formatHours(Math.abs(time)));
	}
	if (limiting === 'days' && dueBy !== null && dueBy !== undefined) {
		const left = daysBetween(now, new Date(dueBy));
		return left === 0 ? 'due today' : say(left, days(Math.abs(left)));
	}
	return '';
}

/** Looks up the bike a part is on, and the wheel it hangs on. */
export function placesOf(
	bikes: Bike[],
	parts: Component[]
): (id: string) => { bike: Bike | null; side: WheelSide | null } {
	const bikeById = new Map(bikes.map((bike) => [bike.id, bike]));
	const partById = new Map(parts.map((part) => [part.id, part]));
	return (id) => {
		let current = id;
		let side: WheelSide | null = null;
		// Mount trees are shallow; the bound only guards against bad data.
		for (let depth = 0; depth < 16; depth += 1) {
			const bike = bikeById.get(current);
			if (bike !== undefined) {
				return { bike, side };
			}
			const mount = partById.get(current)?.mount;
			if (mount === null || mount === undefined) {
				break;
			}
			if (mount.slot === 'front_wheel') {
				side = 'front';
			} else if (mount.slot === 'rear_wheel') {
				side = 'rear';
			}
			current = mount.parent_id;
		}
		return { bike: null, side: null };
	};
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
