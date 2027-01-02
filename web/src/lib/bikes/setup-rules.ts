import type { components } from '#lib/api/schema.js';
import { dayProblem, startOfDay } from '#lib/shared/day.js';
import { type UnitSystem, parseDistance } from '#lib/shared/format.js';
import { makeFields } from '#lib/parts/make.js';
import { ruleAction } from '#lib/service/status.js';
import {
	either,
	newReminder,
	reminderKinds,
	reminderRule,
	reminderInterval,
	type Reminder
} from '#lib/service/reminder.js';
import { isAdded, type SetupPart } from './setup.js';

type CatalogItem = components['schemas']['CatalogItem'];
type ComponentType = components['schemas']['ComponentType'];
type ComponentTypeEntry = components['schemas']['ComponentTypeEntry'];
type CreateBike = components['schemas']['CreateBike'];
type RuleTemplate = components['schemas']['RuleTemplate'];
type ServiceKind = components['schemas']['ServiceKind'];

/** A reminder on offer for an added part or the bike, ticked or not. */
export interface SetupRule {
	/** `<part path or "bike">:<service kind>` */
	key: string;
	/** Path of the part, `null` for the bike itself. */
	part: string | null;
	/** The part's name, `null` for the bike itself. */
	subject: string | null;
	/** Which service, and whose interval it uses. */
	reminder: Reminder;
	selected: boolean;
	/** The day it was last done, from a date input; empty: never, all the part has ridden counts. */
	lastService: string;
}

/** A service that a part, or the bike itself, can get a reminder for. */
export interface SetupService {
	kind: ServiceKind;
	/** There is a usual interval for it. */
	usual: boolean;
	/** Its reminder, ticked or not; `null` as long as it has no interval. */
	rule: SetupRule | null;
}

type Target = Pick<SetupPart, 'type' | 'subtype'>;

export const templatesOf = (type: ComponentType, templates: RuleTemplate[]): RuleTemplate[] =>
	templates.filter((template) => template.component_type === type);

export function setupRule(part: SetupPart | null, reminder: Reminder): SetupRule {
	return {
		key: `${part?.path ?? 'bike'}:${reminder.kind}`,
		part: part?.path ?? null,
		subject: part?.name ?? null,
		reminder,
		selected: false,
		lastService: ''
	};
}

/**
 * The usual reminders for the added parts and the bike itself, none ticked:
 * the rider picks what to be reminded of.
 */
export function setupRules(
	parts: SetupPart[],
	/** The usual intervals for a part, `null` for the bike itself. */
	usualOf: (part: SetupPart | null) => RuleTemplate[],
	types: ComponentTypeEntry[],
	units: UnitSystem
): SetupRule[] {
	const suggest = (target: Target, part: SetupPart | null): SetupRule[] => {
		const usual = usualOf(part);
		const kinds = reminderKinds(target, types, []);
		return usual
			.filter(({ kind }) => kinds.includes(kind))
			.map(({ kind }) => setupRule(part, newReminder(kind, usual, types, units)));
	};
	return [
		...suggest({ type: 'bike', subtype: null }, null),
		...parts.filter((part) => isAdded(part, parts)).flatMap((part) => suggest(part, part))
	];
}

/**
 * Fresh suggestions with what the rider changed on the ones before, and the
 * reminders of their own that these parts can have.
 */
export function keepRules(
	fresh: SetupRule[],
	before: SetupRule[],
	parts: SetupPart[],
	types: ComponentTypeEntry[]
): SetupRule[] {
	const known = new Map(before.map((rule) => [rule.key, rule]));
	const suggested = new Set(fresh.map((rule) => rule.key));
	const kept = before.filter(({ key, part: path, reminder }) => {
		const part = parts.find((p) => p.path === path);
		return (
			!suggested.has(key) &&
			part !== undefined &&
			reminderKinds(part, types, []).includes(reminder.kind)
		);
	});
	return [
		...fresh.map((rule) => {
			const { selected, lastService, reminder } = known.get(rule.key) ?? rule;
			return { ...rule, selected, lastService, reminder };
		}),
		...kept
	];
}

/** Whether both cannot be set up: a chain runs on wax or on lube. */
export function excludes(a: SetupRule, b: SetupRule): boolean {
	return a.part === b.part && either[a.reminder.kind] === b.reminder.kind;
}

/** "Wax every 400 km" */
export function ruleTitle(
	{ reminder }: SetupRule,
	templates: RuleTemplate[],
	units: UnitSystem
): string {
	return `${ruleAction(reminder.kind)} every ${reminderInterval(reminder, templates, units)}`;
}

/** Why the day of the last service cannot be right, `null` if it can. */
export function lastServiceProblem(rule: SetupRule, now: Date): string | null {
	return rule.selected && rule.lastService !== '' ? dayProblem(rule.lastService, now) : null;
}

/** The `build` of `POST /v1/bikes` for what is ticked. */
export function buildRequest(
	buildId: string,
	parts: SetupPart[],
	rules: SetupRule[],
	templates: RuleTemplate[],
	items: CatalogItem[],
	units: UnitSystem
): NonNullable<CreateBike['build']> {
	const typeOf = (path: string | null): ComponentType =>
		parts.find((part) => part.path === path)?.type ?? 'bike';
	return {
		id: buildId,
		omit: parts.filter((p) => !p.optional && !p.selected).map((p) => p.path),
		include: parts.filter((p) => p.optional && p.selected).map((p) => p.path),
		rules: rules
			.filter((rule) => rule.selected)
			.map(({ part, reminder, lastService }) => ({
				part,
				...reminderRule(reminder, templatesOf(typeOf(part), templates), units),
				last_service_at: lastService === '' ? null : startOfDay(lastService).toISOString()
			})),
		starts: parts
			.filter((p) => isAdded(p, parts) && (p.mountedOn !== '' || p.riddenBefore.trim() !== ''))
			.map((p) => ({
				path: p.path,
				mounted_at: p.mountedOn === '' ? null : startOfDay(p.mountedOn).toISOString(),
				initial_distance: p.riddenBefore.trim() === '' ? null : parseDistance(p.riddenBefore, units)
			})),
		makes: parts
			.filter(
				(p) =>
					isAdded(p, parts) &&
					(p.make.brand.trim() !== p.built.make.brand || p.make.model.trim() !== p.built.make.model)
			)
			.map((p) => ({ path: p.path, ...makeFields(items, p.type, p.make) }))
	};
}
