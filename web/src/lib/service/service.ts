import type { components } from '#lib/api/schema.js';
import {
	distanceUnit,
	formatDays,
	formatDistance,
	formatShortDate,
	metresPer,
	type UnitSystem
} from '#lib/shared/format.js';
import { productName } from './products.js';
import { byUrgency, statusOf } from './status.js';

type MeasurementKind = components['schemas']['MeasurementKind'];
type ServiceKind = components['schemas']['ServiceKind'];
type ServiceRule = components['schemas']['ServiceRule'];
type Wear = components['schemas']['Wear'];
type RuleTemplate = components['schemas']['RuleTemplate'];
type ComponentTypeEntry = components['schemas']['ComponentTypeEntry'];
type Subtype = components['schemas']['Subtype'];
type CatalogItem = components['schemas']['CatalogItem'];

/** A chip on the service sheet: a service kind, or a measurement on its own. */
export type SheetKind = ServiceKind | 'measure';

/** What can happen to a part: a service, a measurement, or coming on and off. */
export type Happening = SheetKind | 'mounted' | 'unmounted';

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
	lower_leg_service: 'Lower legs',
	air_can_service: 'Air can',
	damper_service: 'Full service',
	measure: 'Measure'
};

export function kindLabel(kind: SheetKind): string {
	return kindLabels[kind];
}

/**
 * The chips for a part, from its component type (`/v1/component-types`):
 * the service kinds that fit it, except `replace` (swapping has its own
 * sheet), plus "Measure" where the type's measurement is taken on its own.
 */
export function sheetKinds(
	type: Pick<ComponentTypeEntry, 'service_kinds' | 'measure_alone'>
): SheetKind[] {
	const kinds: SheetKind[] = type.service_kinds.filter((k) => k !== 'replace');
	if (type.measure_alone) {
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
	const urgent = rules.filter((r) => statusOf(r) !== 'ok').sort(byUrgency)[0];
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

/** A hot wax lasts far longer than a drip wax; subtypes of lubricants in the catalog. */
export type WaxForm = Extract<Subtype, 'hot_wax' | 'drip_wax'>;

export function waxFormOf(item: Pick<CatalogItem, 'subtype'> | undefined): WaxForm | null {
	const form = item?.subtype;
	return form === 'hot_wax' || form === 'drip_wax' ? form : null;
}

/** A choice in a list of products. */
export interface Product {
	id: string;
	label: string;
	/** Stands for any product that is not listed. */
	other: boolean;
}

/** The waxes of one form: the catalog's stand-in for any other first, then by name. */
export function waxesOf(catalog: CatalogItem[], form: WaxForm): Product[] {
	return choices(
		catalog.filter((item) => item.subtype === form),
		form === 'hot_wax' ? 'Other hot wax' : 'Other drip wax'
	);
}

/** The sealants, in the same order. */
export function sealantsOf(catalog: CatalogItem[]): Product[] {
	return choices(catalog, 'Other sealant');
}

function choices(items: CatalogItem[], other: string): Product[] {
	return items
		.map((item) => ({
			id: item.id,
			other: item.generic,
			label: item.generic ? other : productName(item)
		}))
		.sort((a, b) => Number(b.other) - Number(a.other) || a.label.localeCompare(b.label));
}

/** As people type it: "Caffélatex" without the accent, "Stan's" without the apostrophe. */
function plain(text: string): string {
	return text
		.normalize('NFD')
		.replace(/[\p{Mn}'’]/gu, '')
		.toLowerCase();
}

/** Products with every word of `query`, then the one for all that are not listed. */
export function findProducts(products: Product[], query: string): Product[] {
	const words = plain(query).split(/\s+/).filter(Boolean);
	if (words.length === 0) {
		return products;
	}
	const matches = products.filter(
		({ label, other }) => !other && words.every((word) => plain(label).includes(word))
	);
	return [...matches, ...products.filter((p) => p.other)];
}

type Interval = components['schemas']['Interval'];

export interface Preset {
	/** "250 km", "2 weeks" */
	label: string;
	/** In the rule's push-back unit: metres, seconds or days. */
	amount: number;
	/** Over the push-back budget of a limited rule (brake bleed). */
	disabled: boolean;
}

/** The unit a custom push-back is typed in, for a rule's push-back unit. */
export function customUnit(interval: Interval, units: UnitSystem): string {
	switch (interval) {
		case 'distance':
			return distanceUnit(units);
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
			return Math.round(value * metresPer[units]);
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
	const limiting = rule.push_back_unit;
	const { deferred } = rule.status;
	const [interval, used] =
		limiting === 'distance'
			? [rule.interval_distance, deferred.distance]
			: limiting === 'moving_time'
				? [rule.interval_moving_time, deferred.moving_time]
				: [rule.interval_days, deferred.days];
	if (interval === null) {
		return null;
	}
	// The API allows at most half an interval per cycle.
	return Math.max(0, Math.floor(interval / 2) - used);
}

/**
 * Push-back presets in the rule's `push_back_unit` (never percent): weeks
 * and months for days, km or mi for distance, hours for moving time.
 * Brakes get longer steps.
 */
export function deferralPresets(rule: ServiceRule, units: UnitSystem): Preset[] {
	const budget = deferralBudget(rule);
	const presets: Omit<Preset, 'disabled'>[] = [];
	switch (rule.push_back_unit) {
		case 'distance': {
			const unit = distanceUnit(units);
			const factor = metresPer[units];
			for (const n of [100, 250, 500]) {
				presets.push({ label: `${String(n)} ${unit}`, amount: Math.round(n * factor) });
			}
			break;
		}
		case 'moving_time':
			for (const n of [5, 10, 20]) {
				presets.push({ label: `${String(n)} h`, amount: n * 3600 });
			}
			break;
		case 'days':
			for (const days of rule.kind === 'brake_bleed' ? [14, 30, 90] : [7, 14, 30]) {
				presets.push({ label: formatDays(days), amount: days });
			}
			break;
	}
	return presets.map((p) => ({ ...p, disabled: budget !== null && p.amount > budget }));
}

/** The request body for pushing `rule` back by `amount` (in its push-back unit). */
export function deferralBody(
	rule: ServiceRule,
	amount: number
): { extend_distance?: number; extend_moving_time?: number; extend_days?: number } {
	switch (rule.push_back_unit) {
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
 * `{ value: "Jan 1", detail: "in 14 days" }` or `{ value: "250 km", detail: "left" }`.
 */
export function nextDue(
	rule: ServiceRule,
	amount: number,
	units: UnitSystem,
	now: Date
): { value: string; detail: string } {
	const { status } = rule;
	switch (rule.push_back_unit) {
		case 'distance': {
			const left = Math.max(status.remaining_distance ?? 0, 0) + amount;
			return { value: formatDistance(left, units), detail: 'left' };
		}
		case 'moving_time': {
			const left = Math.max(status.remaining_moving_time ?? 0, 0) + amount;
			return { value: `${String(Math.round(left / 3600))} h`, detail: 'left' };
		}
		case 'days': {
			const dueBy = status.due_by === null ? now : new Date(status.due_by);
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

/** Whether a rule can be pushed back: once it is soon or due, unless measuring decides or the chain sounds dry. */
export function canPushBack(rule: ServiceRule | undefined): rule is ServiceRule {
	return (
		rule !== undefined &&
		rule.deferral !== 'measure_instead' &&
		rule.status.noted_dry === null &&
		statusOf(rule) !== 'ok'
	);
}

/**
 * The rule "Push back" is about: the one of the chosen kind, else the most
 * urgent other one. So it stays on offer whatever kind is chosen, as long as
 * the part has a rule to push back.
 */
export function ruleToPushBack(
	kinds: SheetKind[],
	rules: ServiceRule[],
	chosen: SheetKind
): ServiceRule | undefined {
	const pushable = rules
		.filter((r) => kinds.includes(r.kind) && canPushBack(r))
		.sort((a, b) => b.status.progress - a.status.progress);
	return pushable.find((r) => r.kind === chosen) ?? pushable[0];
}

/** Whether a part of this type and subtype takes this kind of service. */
export function fits(
	entry: ComponentTypeEntry | undefined,
	subtype: Subtype | null,
	kind: RuleTemplate['kind']
): boolean {
	if (entry === undefined) {
		return false;
	}
	const override = entry.subtype_overrides.find((o) => o.subtype === subtype);
	if (override !== undefined) {
		return override.serviceable && override.service_kinds.includes(kind);
	}
	return entry.serviceable && entry.service_kinds.includes(kind);
}

/** What is filled in for a service that is not logged yet. */
export interface ServiceDraft {
	measured: string;
	/** Now if `null`. */
	when: string | null;
	/** The catalog entry of the wax or sealant. */
	product: string | undefined;
	/** Swap to the spare chain with it. */
	swap: boolean;
}

/** How far a rule is to be pushed back; the usual preset until one is picked for it. */
export interface PushBackDraft {
	picked: { rule: string; preset: number | 'custom' } | null;
	custom: string;
}

/** A note as the API takes it: `null` for an empty one. */
export function noteText(note: string): string | null {
	return note.trim() === '' ? null : note.trim();
}
