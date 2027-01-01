import type { components } from '#lib/api/schema.js';
import type { UnitSystem } from '#lib/shared/format.js';
import { ruleInterval } from './texts.js';
import {
	fieldTexts,
	kindUnits,
	optionNote,
	ownIntervals,
	readOwn,
	sourceLabels,
	type Choice,
	type IntervalSource,
	type OwnTexts
} from './rule-card.js';
import { fits } from './service.js';

type ComponentType = components['schemas']['ComponentType'];
type ComponentTypeEntry = components['schemas']['ComponentTypeEntry'];
type Subtype = components['schemas']['Subtype'];
type CreateRule = components['schemas']['CreateRule'];
type RuleTemplate = components['schemas']['RuleTemplate'];
type ServiceKind = components['schemas']['ServiceKind'];

/** A service rule being set up: one service, and which interval it uses. */
export interface Reminder {
	kind: ServiceKind;
	source: IntervalSource;
	/** The fields for the user's own interval, one per unit `kind` counts in. */
	texts: OwnTexts;
}

/** Title of the page for a reminder while a part is added, with the way back to its form. */
export interface ReminderHeader {
	title: string;
	note: string;
	back: () => void;
}

/** A chain runs on wax or on lube, never on both. */
export const either: Partial<Record<ServiceKind, ServiceKind>> = { wax: 'lube', lube: 'wax' };

/** The services a part can get a reminder for, next to those that have one (`taken`). */
export function reminderKinds(
	part: { type: ComponentType; subtype?: Subtype | null },
	types: ComponentTypeEntry[],
	taken: ServiceKind[]
): ServiceKind[] {
	const type = types.find((entry) => entry.key === part.type);
	return (type?.service_kinds ?? []).filter((kind) => {
		const other = either[kind];
		return (
			fits(type, part.subtype ?? null, kind) &&
			!taken.includes(kind) &&
			(other === undefined || !taken.includes(other))
		);
	});
}

const templateFor = (kind: ServiceKind, templates: RuleTemplate[]): RuleTemplate | undefined =>
	templates.find((template) => template.kind === kind);

/** How a reminder for `kind` starts: with the usual interval, else with the user's own. */
export function newReminder(
	kind: ServiceKind,
	templates: RuleTemplate[],
	types: ComponentTypeEntry[],
	units: UnitSystem
): Reminder {
	const template = templateFor(kind, templates);
	return {
		kind,
		source: template?.interval_source ?? 'own',
		texts: fieldTexts(kindUnits(kind, types), template ?? ownIntervals({}), units)
	};
}

/** The intervals to choose from; the user's own is always there. */
export function reminderChoices(
	kind: ServiceKind,
	templates: RuleTemplate[],
	units: UnitSystem
): Choice[] {
	const options = templateFor(kind, templates)?.options ?? [];
	return [
		...options.map((option) => ({
			source: option.source,
			label: sourceLabels[option.source],
			note: optionNote(option),
			value: ruleInterval(option, units)
		})),
		{ source: 'own', label: sourceLabels.own, note: 'Set it yourself', value: null }
	];
}

/** The rule to create; `null` when the user's own interval is none. */
export function reminderRule(
	{ kind, source, texts }: Reminder,
	templates: RuleTemplate[],
	units: UnitSystem
): Omit<CreateRule, 'component_id'> | null {
	const template = templateFor(kind, templates);
	if (source !== 'own' && template !== undefined) {
		return { template: template.key, interval_source: source };
	}
	const amounts = readOwn(texts, units);
	return amounts === null ? null : { kind, ...ownIntervals(amounts) };
}

/** "400 km"; empty when the user's own interval is none. */
export function reminderInterval(
	reminder: Reminder,
	templates: RuleTemplate[],
	units: UnitSystem
): string {
	const { kind, source, texts } = reminder;
	const intervals =
		source === 'own'
			? ownIntervals(readOwn(texts, units) ?? {})
			: templateFor(kind, templates)?.options.find((option) => option.source === source);
	return ruleInterval(intervals, units);
}

/** "Every 400 km"; an icon next to it says whose interval it is. */
export function reminderText(
	reminder: Reminder,
	templates: RuleTemplate[],
	units: UnitSystem
): string {
	return `Every ${reminderInterval(reminder, templates, units)}`;
}
