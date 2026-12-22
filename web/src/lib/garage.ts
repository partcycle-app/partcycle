import type { components } from './api/schema';
import { daysBetween, formatDistance, formatHours, type UnitSystem } from './format';

type Bike = components['schemas']['Bike'];
type Component = components['schemas']['Component'];
type ServiceKind = components['schemas']['ServiceKind'];
type ServiceRule = components['schemas']['ServiceRule'];

export type Status = 'ok' | 'soon' | 'due';

/** Share of an interval from which a rule shows as "Soon" (docs/design-system.md). */
export const soonFrom = 0.8;

export interface Task {
	ruleId: string;
	/** Where the task leads: the part's page, or the bike's for rules on the bike itself. */
	target: { part: string } | { bike: string };
	/** e.g. "Wax Chain B" */
	title: string;
	bikeName: string | null;
	/** e.g. "10 km overdue", "~300 km left", "due in 3 days" */
	detail: string;
	status: Exclude<Status, 'ok'>;
	progress: number;
}

export interface BikeSummary {
	id: string;
	name: string;
	model: string | null;
	distance: string;
	/** Rules that need attention: `due` + `soon`. */
	tasks: number;
	due: number;
	soon: number;
	status: Status;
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

export function statusOf(rule: ServiceRule): Status {
	if (rule.status.due) {
		return 'due';
	}
	return rule.status.progress >= soonFrom ? 'soon' : 'ok';
}

const rank: Record<Status, number> = { ok: 0, soon: 1, due: 2 };

export function worst(a: Status, b: Status): Status {
	return rank[a] >= rank[b] ? a : b;
}

/** What is left (or overdue) on the interval that matters most for the rule. */
export function ruleDetail(rule: ServiceRule, units: UnitSystem, now: Date): string {
	const { remaining_distance: distance, remaining_moving_time: time, due_by: dueBy } = rule.status;
	if (distance !== null && distance !== undefined) {
		return distance < 0
			? `${formatDistance(-distance, units)} overdue`
			: `~${formatDistance(distance, units)} left`;
	}
	if (time !== null && time !== undefined) {
		return time < 0 ? `${formatHours(-time)} overdue` : `~${formatHours(time)} left`;
	}
	if (dueBy !== null && dueBy !== undefined) {
		const days = daysBetween(now, new Date(dueBy));
		if (days === 0) {
			return 'due today';
		}
		return days < 0 ? `${String(-days)} days overdue` : `due in ${String(days)} days`;
	}
	return '';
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

	function bikeOf(id: string): Bike | null {
		let current = id;
		// Mount trees are shallow; the bound only guards against bad data.
		for (let depth = 0; depth < 16; depth += 1) {
			const bike = bikeById.get(current);
			if (bike !== undefined) {
				return bike;
			}
			const parent = partById.get(current)?.mount?.parent_id;
			if (parent === undefined) {
				return null;
			}
			current = parent;
		}
		return null;
	}

	const tasks: Task[] = [];
	const perBike = new Map<string, { due: number; soon: number; status: Status }>();
	for (const rule of rules) {
		const status = statusOf(rule);
		const bike = bikeOf(rule.component_id);
		if (bike !== null) {
			const summary = perBike.get(bike.id) ?? { due: 0, soon: 0, status: 'ok' };
			summary.status = worst(summary.status, status);
			if (status !== 'ok') {
				summary[status] += 1;
			}
			perBike.set(bike.id, summary);
		}
		if (status === 'ok') {
			continue;
		}
		const part = partById.get(rule.component_id);
		tasks.push({
			ruleId: rule.id,
			target: bikeById.has(rule.component_id)
				? { bike: rule.component_id }
				: { part: rule.component_id },
			title: taskTitle(rule.kind, part?.name ?? null),
			bikeName: bike?.name ?? null,
			detail: ruleDetail(rule, units, now),
			status,
			progress: rule.status.progress
		});
	}
	tasks.sort((a, b) => rank[b.status] - rank[a.status] || b.progress - a.progress);

	return {
		tasks,
		bikes: bikes.map((bike) => {
			const summary = perBike.get(bike.id) ?? { due: 0, soon: 0, status: 'ok' as const };
			return {
				id: bike.id,
				name: bike.name,
				model:
					[bike.brand, bike.model].filter((v) => v !== null && v !== undefined).join(' ') || null,
				distance: formatDistance(bike.usage.distance, units),
				tasks: summary.due + summary.soon,
				due: summary.due,
				soon: summary.soon,
				status: summary.status
			};
		})
	};
}
