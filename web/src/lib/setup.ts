import type { components } from './api/schema';
import { dayProblem, startOfDay } from './day';
import { groupBySlot, groupLabels, groupOrder, type GroupKey } from './bike';
import { formatDistance, formatHours, formatShortDate, type UnitSystem } from './format';
import { taskTitle } from './garage';
import { formatDays } from './part';

type CatalogBuild = components['schemas']['CatalogBuild'];
type ComponentType = components['schemas']['ComponentType'];
type ComponentTypeEntry = components['schemas']['ComponentTypeEntry'];
type CreateBike = components['schemas']['CreateBike'];
type RuleTemplate = components['schemas']['RuleTemplate'];

/** One part of the build in the setup guide, ticked or not. */
export interface SetupPart {
	/** Slot path from the bike, e.g. `front_wheel/tire`. */
	path: string;
	/** Path of the part it is mounted on, `null` for the bike. */
	parent: string | null;
	type: ComponentType;
	subtype: string | null;
	/** e.g. "Front tire" */
	name: string;
	group: GroupKey;
	/** The build offers it unticked (wheel bearings). */
	optional: boolean;
	selected: boolean;
	/** The day it was mounted, from a date input; empty: like the part it hangs on. */
	mountedOn: string;
	/** What it had ridden before, as typed; empty: the usual. */
	riddenBefore: string;
}

/** The group of the innermost slot on the path that has one, as in the part tree. */
function groupOf(path: string): GroupKey {
	const slot = path.split('/').findLast((key) => key in groupBySlot);
	return groupBySlot[slot ?? ''] ?? 'frame';
}

/** The build's parts as the guide shows them: optional ones unticked. */
export function setupParts(build: CatalogBuild): SetupPart[] {
	return build.parts.map((part) => {
		const cut = part.path.lastIndexOf('/');
		return {
			path: part.path,
			parent: cut === -1 ? null : part.path.slice(0, cut),
			type: part.type,
			subtype: part.subtype ?? null,
			name: part.name,
			group: groupOf(part.path),
			optional: part.optional,
			selected: !part.optional,
			mountedOn: '',
			riddenBefore: ''
		};
	});
}

/** The part and everything it hangs on, up to the bike. */
function withParents(part: SetupPart, parts: SetupPart[]): SetupPart[] {
	const line: SetupPart[] = [];
	let current: SetupPart | undefined = part;
	while (current !== undefined) {
		line.push(current);
		const { parent }: SetupPart = current;
		current = parent === null ? undefined : parts.find((p) => p.path === parent);
	}
	return line;
}

/** Whether a part is added: ticked, and so is everything it hangs on. */
export function isAdded(part: SetupPart, parts: SetupPart[]): boolean {
	return withParents(part, parts).every((p) => p.selected);
}

/** The day a part was mounted, its own or that of the part it came with; empty: the usual. */
export function mountedDay(part: SetupPart, parts: SetupPart[]): string {
	return withParents(part, parts).find((p) => p.mountedOn !== '')?.mountedOn ?? '';
}

/** Since when parts without a day of their own count, in words. */
export interface UsualStart {
	/** "Today", "First ride" */
	label: string;
	/** What counts for such a part. */
	note: string;
	/** What counts on top of a distance of its own, e.g. "all rides of the bike". */
	rides: string;
}

/** What counts for a part, in one sentence. */
export function startNote(
	part: SetupPart,
	parts: SetupPart[],
	usual: UsualStart,
	units: UnitSystem,
	now: Date
): string {
	const day = mountedDay(part, parts);
	const rides =
		day === '' ? usual.rides : `all rides since ${formatShortDate(startOfDay(day), now)}`;
	const before = parseDistance(part.riddenBefore, units);
	if (part.riddenBefore.trim() !== '' && before !== null) {
		return `${formatDistance(before, units)} plus ${rides}.`;
	}
	return day === '' ? usual.note : `${rides.replace('all', 'All')} count.`;
}

/** What is wrong with a part's own start. */
export function startProblem(
	part: SetupPart,
	units: UnitSystem,
	now: Date
): { field: 'day' | 'ridden'; message: string } | null {
	const day = part.mountedOn === '' ? null : dayProblem(part.mountedOn, now);
	if (day !== null) {
		return { field: 'day', message: day };
	}
	return parseDistance(part.riddenBefore, units) === null
		? {
				field: 'ridden',
				message: `Enter a distance in ${units === 'imperial' ? 'mi' : 'km'}, or leave it empty.`
			}
		: null;
}

export interface PartGroupPlan {
	key: GroupKey;
	label: string;
	parts: SetupPart[];
}

/** Parts in the part tree's group order, for "Check the parts". */
export function groupParts(parts: SetupPart[]): PartGroupPlan[] {
	return groupOrder
		.map((key) => ({
			key,
			label: groupLabels[key],
			parts: parts.filter((part) => part.group === key)
		}))
		.filter((group) => group.parts.length > 0);
}

/** One suggested service rule: a template for an added part or the bike. */
export interface SetupRule {
	/** `<part path or "bike">:<template key>` */
	key: string;
	/** Path of the part, `null` for the bike itself. */
	part: string | null;
	template: string;
	/** "Wax every 400 km" */
	title: string;
	/** The part's name, `null` for the bike itself. */
	subject: string | null;
	selected: boolean;
	/** The day it was last done, from a date input; empty: never, all the part has ridden counts. */
	lastService: string;
}

/** Fresh suggestions with what the rider changed on the ones before. */
export function keepRules(fresh: SetupRule[], before: SetupRule[]): SetupRule[] {
	const known = new Map(before.map((rule) => [rule.key, rule]));
	return fresh.map((rule) => {
		const { selected, lastService } = known.get(rule.key) ?? rule;
		return { ...rule, selected, lastService };
	});
}

/** Why the day of the last service cannot be right, `null` if it can. */
export function lastServiceProblem(rule: SetupRule, now: Date): string | null {
	return rule.selected && rule.lastService !== '' ? dayProblem(rule.lastService, now) : null;
}

/** Whether a part of this type and subtype takes this kind of service. */
export function fits(
	entry: ComponentTypeEntry | undefined,
	subtype: string | null,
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

/** "every 400 km", "every 50 h", "every 1 year" */
export function templateInterval(template: RuleTemplate, units: UnitSystem): string {
	const every: string[] = [];
	if (template.interval_distance !== null && template.interval_distance !== undefined) {
		every.push(formatDistance(template.interval_distance, units));
	}
	if (template.interval_moving_time !== null && template.interval_moving_time !== undefined) {
		every.push(formatHours(template.interval_moving_time));
	}
	if (template.interval_days !== null && template.interval_days !== undefined) {
		every.push(formatDays(template.interval_days));
	}
	return every.length === 0 ? '' : `every ${every.join(' or ')}`;
}

/**
 * The templates that fit the added parts and the bike itself, none ticked: the
 * rider picks what to be reminded of.
 */
export function setupRules(
	parts: SetupPart[],
	templates: RuleTemplate[],
	types: ComponentTypeEntry[],
	units: UnitSystem
): SetupRule[] {
	const byKey = new Map(types.map((entry) => [entry.key, entry]));
	const targets = [
		{ part: null, type: 'bike' as ComponentType, subtype: null, name: null },
		...parts
			.filter((part) => isAdded(part, parts))
			.map((part) => ({
				part: part.path,
				type: part.type,
				subtype: part.subtype,
				name: part.name
			}))
	];
	const rules: SetupRule[] = [];
	for (const target of targets) {
		for (const template of templates) {
			if (
				template.component_type !== target.type ||
				!fits(byKey.get(target.type), target.subtype, template.kind)
			) {
				continue;
			}
			const action = taskTitle(template.kind, null);
			const interval = templateInterval(template, units);
			rules.push({
				key: `${target.part ?? 'bike'}:${template.key}`,
				part: target.part,
				template: template.key,
				title: interval === '' ? action : `${action} ${interval}`,
				subject: target.name,
				selected: false,
				lastService: ''
			});
		}
	}
	return rules;
}

/** The `build` of `POST /v1/bikes` for what is ticked. */
export function buildRequest(
	buildId: string,
	parts: SetupPart[],
	rules: SetupRule[],
	units: UnitSystem
): NonNullable<CreateBike['build']> {
	return {
		id: buildId,
		omit: parts.filter((p) => !p.optional && !p.selected).map((p) => p.path),
		include: parts.filter((p) => p.optional && p.selected).map((p) => p.path),
		rules: rules
			.filter((rule) => rule.selected)
			.map((rule) => ({
				part: rule.part,
				template: rule.template,
				last_service_at: rule.lastService === '' ? null : startOfDay(rule.lastService).toISOString()
			})),
		starts: parts
			.filter((p) => isAdded(p, parts) && (p.mountedOn !== '' || p.riddenBefore.trim() !== ''))
			.map((p) => ({
				path: p.path,
				mounted_at: p.mountedOn === '' ? null : startOfDay(p.mountedOn).toISOString(),
				initial_distance: p.riddenBefore.trim() === '' ? null : parseDistance(p.riddenBefore, units)
			}))
	};
}

/** Metres from what the rider typed in their unit, see `parseNumber`. */
export function parseDistance(value: string, units: UnitSystem): number | null {
	const number = parseNumber(value);
	return number === null ? null : Math.round(number * (units === 'imperial' ? 1609.344 : 1000));
}

/**
 * The number that the rider typed, 0 for nothing, `null` for nonsense. Commas
 * and points work both ways, as in "1,200.5" and "1.200,5": a separator
 * before exactly three digits groups thousands, any other is the decimal one.
 */
export function parseNumber(value: string): number | null {
	const trimmed = value.replace(/\s/g, '');
	if (trimmed === '') {
		return 0;
	}
	const grouped = /^([1-9]\d{0,2}(?:([.,])\d{3})(?:\2\d{3})*)(?:(?!\2)[.,](\d*))?$/.exec(trimmed);
	const plain = /^(\d*)(?:[.,](\d*))?$/.exec(trimmed);
	const [whole, decimals] =
		grouped === null ? [plain?.[1], plain?.[2]] : [grouped[1]?.replace(/[.,]/g, ''), grouped[3]];
	const number = Number.parseFloat(`${whole ?? ''}.${decimals ?? ''}`);
	return Number.isFinite(number) ? number : null;
}
