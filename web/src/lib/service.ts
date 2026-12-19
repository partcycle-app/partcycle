import type { components } from './api/schema';
import { statusOf } from './garage';
import { formatDistance, formatShortDate, type UnitSystem } from './format';
import { formatDays } from './part';

type Component = components['schemas']['Component'];
type MeasurementKind = components['schemas']['MeasurementKind'];
type ServiceKind = components['schemas']['ServiceKind'];
type ServiceRule = components['schemas']['ServiceRule'];
type Wear = components['schemas']['Wear'];

/** What a sheet hands back after saving: the toast to show and its undo. */
export interface Done {
	message: string;
	undo?: () => Promise<unknown>;
}

/** A chip on the service sheet: a service kind, or a measurement on its own. */
export type SheetKind = ServiceKind | 'measure';

/** Chip labels: short, the sheet title already names the part. */
const kindLabels: Record<SheetKind, string> = {
	wax: 'Wax',
	lube: 'Lube',
	clean: 'Clean',
	sealant_refresh: 'Sealant',
	brake_bleed: 'Bleed',
	pad_check: 'Pad check',
	check: 'Check',
	replace: 'Replace',
	truing: 'Truing',
	hub_service: 'Hub service',
	freehub_service: 'Freehub service',
	overhaul: 'Overhaul',
	measure: 'Measure'
};

export function kindLabel(kind: SheetKind): string {
	return kindLabels[kind];
}

/**
 * The service kinds that make sense per component type, most common first.
 * `replace` is never offered here: swapping a part has its own sheet.
 */
const kindsByType: Record<string, ServiceKind[]> = {
	bike: ['clean', 'brake_bleed', 'check', 'overhaul'],
	chain: ['wax', 'lube', 'clean'],
	cassette: ['clean', 'check'],
	tire: ['sealant_refresh', 'check'],
	pads: ['pad_check'],
	rotor: ['clean', 'check'],
	front_wheel: ['truing', 'hub_service', 'check'],
	rear_wheel: ['truing', 'hub_service', 'check'],
	freehub: ['freehub_service', 'clean'],
	bearing: ['check', 'overhaul'],
	bottom_bracket: ['check', 'overhaul'],
	headset: ['check', 'overhaul']
};

/** The measurement taken on a component type, if any (fixed by the API). */
const measurementByType: Record<string, MeasurementKind> = {
	chain: 'chain_elongation',
	tire: 'tread_depth',
	pads: 'pad_thickness',
	rotor: 'rotor_thickness'
};

export function measurementOf(type: string): MeasurementKind | null {
	return measurementByType[type] ?? null;
}

/**
 * The chips for a part: the kinds of its type, plus any kind one of its
 * rules waits for, plus "Measure" where the type has a measurement.
 */
export function sheetKinds(type: string, rules: Pick<ServiceRule, 'kind'>[]): SheetKind[] {
	const kinds: SheetKind[] = [...(kindsByType[type] ?? ['check', 'clean', 'overhaul'])];
	for (const rule of rules) {
		if (rule.kind !== 'replace' && !kinds.includes(rule.kind)) {
			kinds.push(rule.kind);
		}
	}
	if (measurementOf(type) !== null) {
		kinds.push('measure');
	}
	return kinds;
}

/**
 * The chip to preselect: what the caller asked for (`?kind=`), else the most
 * urgent due or soon rule, else the first chip. A rule that is settled by
 * measuring (chain, rotor) preselects "Measure".
 */
export function defaultKind(
	kinds: SheetKind[],
	rules: ServiceRule[],
	requested: string | null
): SheetKind {
	const asked = kinds.find((k) => k === requested);
	if (asked !== undefined) {
		return asked;
	}
	const urgent = rules
		.filter((r) => statusOf(r) !== 'ok')
		.sort((a, b) => b.status.progress - a.status.progress)[0];
	if (urgent !== undefined) {
		if (urgent.deferral === 'measure_instead' && kinds.includes('measure')) {
			return 'measure';
		}
		const kind = kinds.find((k) => k === urgent.kind);
		if (kind !== undefined) {
			return kind;
		}
	}
	return kinds[0] ?? 'check';
}

/** Stepper settings per measurement kind, in its unit. */
const steppers: Record<MeasurementKind, { step: number; decimals: number; start: number }> = {
	chain_elongation: { step: 0.05, decimals: 2, start: 0.25 },
	tread_depth: { step: 0.1, decimals: 1, start: 3 },
	pad_thickness: { step: 0.1, decimals: 1, start: 3 },
	rotor_thickness: { step: 0.1, decimals: 1, start: 1.8 }
};

export function stepperOf(kind: MeasurementKind): { step: number; decimals: number } {
	return steppers[kind];
}

/**
 * One stepper press from `value` (the field's text). An empty field starts
 * from the latest measurement, else from a typical value.
 */
export function stepValue(
	kind: MeasurementKind,
	value: string,
	direction: 1 | -1,
	latest: number | null
): string {
	const { step, decimals, start } = steppers[kind];
	const current = Number.parseFloat(value.replace(',', '.'));
	if (Number.isNaN(current)) {
		return (latest ?? start).toFixed(decimals);
	}
	return Math.max(0, current + direction * step).toFixed(decimals);
}

/** Reads a measurement field: `null` when empty, `NaN` when not a number. */
export function parseMeasurement(value: string): number | null {
	const trimmed = value.trim().replace(',', '.');
	if (trimmed === '') {
		return null;
	}
	return /^\d*\.?\d+$/.test(trimmed) ? Number.parseFloat(trimmed) : Number.NaN;
}

/** The latest measured value of `kind` from the part's wear list. */
export function latestMeasurement(
	wear: Wear[],
	kind: MeasurementKind
): { value: number; at: Date } | null {
	const latest = wear.find((w) => w.kind === kind)?.latest;
	return latest === null || latest === undefined
		? null
		: { value: latest.value, at: new Date(latest.measured_at) };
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

// Pushing a rule back ("Checked, still ok").

type Interval = components['schemas']['Interval'];

export interface Preset {
	/** "+250 km", "+2 weeks" */
	label: string;
	/** In the unit of the rule's limiting interval: metres, seconds or days. */
	amount: number;
	/** Over the push-back budget of a limited rule (brake bleed). */
	disabled: boolean;
}

const metresPerMile = 1609.344;

/** The unit a custom push-back is typed in, for a rule's limiting interval. */
export function customUnit(interval: Interval, units: UnitSystem): string {
	switch (interval) {
		case 'distance':
			return units === 'imperial' ? 'mi' : 'km';
		case 'moving_time':
			return 'h';
		case 'days':
			return 'days';
	}
}

/** Converts a typed custom amount to the API unit (metres, seconds, days). */
export function customAmount(interval: Interval, value: number, units: UnitSystem): number {
	switch (interval) {
		case 'distance':
			return Math.round(value * (units === 'imperial' ? metresPerMile : 1000));
		case 'moving_time':
			return Math.round(value * 3600);
		case 'days':
			return Math.round(value);
	}
}

/** How much more a limited rule may be pushed back this cycle, `null` without a limit. */
export function deferralBudget(rule: ServiceRule): number | null {
	if (rule.deferral !== 'limited') {
		return null;
	}
	const { limiting, deferred } = rule.status;
	const [interval, used] =
		limiting === 'distance'
			? [rule.interval_distance, deferred.distance]
			: limiting === 'moving_time'
				? [rule.interval_moving_time, deferred.moving_time]
				: [rule.interval_days, deferred.days];
	if (interval === null || interval === undefined) {
		return null;
	}
	// The API allows at most half an interval per cycle.
	return Math.max(0, Math.floor(interval / 2) - used);
}

/**
 * Push-back presets in the unit of the rule's limiting interval (never
 * percent): weeks and months for days, km or mi for distance, hours for
 * moving time. Brakes get longer steps.
 */
export function deferralPresets(rule: ServiceRule, units: UnitSystem): Preset[] {
	const budget = deferralBudget(rule);
	const presets: Omit<Preset, 'disabled'>[] = [];
	switch (rule.status.limiting) {
		case 'distance': {
			const unit = units === 'imperial' ? 'mi' : 'km';
			const factor = units === 'imperial' ? metresPerMile : 1000;
			for (const n of [100, 250, 500]) {
				presets.push({ label: `+${String(n)} ${unit}`, amount: Math.round(n * factor) });
			}
			break;
		}
		case 'moving_time':
			for (const n of [5, 10, 20]) {
				presets.push({ label: `+${String(n)} h`, amount: n * 3600 });
			}
			break;
		case 'days':
			for (const days of rule.kind === 'brake_bleed' ? [14, 30, 90] : [7, 14, 30]) {
				presets.push({ label: `+${formatDays(days)}`, amount: days });
			}
			break;
	}
	return presets.map((p) => ({ ...p, disabled: budget !== null && p.amount > budget }));
}

/** The request body for pushing `rule` back by `amount` (in its limiting unit). */
export function deferralBody(
	rule: ServiceRule,
	amount: number
): { extend_distance?: number; extend_moving_time?: number; extend_days?: number } {
	switch (rule.status.limiting) {
		case 'distance':
			return { extend_distance: amount };
		case 'moving_time':
			return { extend_moving_time: amount };
		case 'days':
			return { extend_days: amount };
	}
}

/**
 * When the rule falls due again after pushing it back by `amount`: an
 * overdue rule first catches up to now, like the API does.
 * `{ value: "Jan 1", detail: "in 14 days" }` or `{ value: "~250 km", detail: "from now" }`.
 */
export function nextDue(
	rule: ServiceRule,
	amount: number,
	units: UnitSystem,
	now: Date
): { value: string; detail: string } {
	const { status } = rule;
	switch (status.limiting) {
		case 'distance': {
			const left = Math.max(status.remaining_distance ?? 0, 0) + amount;
			return { value: `~${formatDistance(left, units)}`, detail: 'left' };
		}
		case 'moving_time': {
			const left = Math.max(status.remaining_moving_time ?? 0, 0) + amount;
			return { value: `~${String(Math.round(left / 3600))} h`, detail: 'left' };
		}
		case 'days': {
			const dueBy =
				status.due_by === null || status.due_by === undefined ? now : new Date(status.due_by);
			const from = dueBy.getTime() < now.getTime() ? now : dueBy;
			const at = new Date(from.getTime() + amount * 86_400_000);
			const days = Math.round((at.getTime() - now.getTime()) / 86_400_000);
			return {
				value: formatShortDate(at, now),
				detail: `in ${String(days)} ${days === 1 ? 'day' : 'days'}`
			};
		}
	}
}

/** Whether the "Checked, still ok" tab applies to a rule. */
export function canPushBack(rule: ServiceRule | undefined): rule is ServiceRule {
	return rule !== undefined && rule.deferral !== 'measure_instead';
}

/** A `datetime-local` value for `date` in the device's time zone. */
export function toLocalInput(date: Date): string {
	const pad = (n: number): string => String(n).padStart(2, '0');
	return `${String(date.getFullYear())}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}
