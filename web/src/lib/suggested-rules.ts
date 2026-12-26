import { api, problemOf } from './api/client.js';
import type { components } from './api/schema';
import type { UnitSystem } from './format.js';
import { ruleAction } from './garage.js';
import { ruleInterval } from './part.js';
import type { Done } from './service.js';
import { fits, templateInterval } from './setup.js';

type ComponentDetail = components['schemas']['ComponentDetail'];
type RuleTemplate = components['schemas']['RuleTemplate'];
type ComponentTypeEntry = components['schemas']['ComponentTypeEntry'];
type CreateRule = components['schemas']['CreateRule'];
type ServiceKind = components['schemas']['ServiceKind'];
type ServiceRule = components['schemas']['ServiceRule'];

/** A reminder that a part could have, but has not. */
export interface SuggestedRule {
	template: string;
	/** "Wax" */
	action: string;
	/** "Suggested every 400 km" */
	note: string;
}

/** What the templates for this very part offer that it has no rule for. */
export function suggestedRules(
	part: Pick<ComponentDetail, 'retired_at'>,
	templates: RuleTemplate[],
	rules: ServiceRule[],
	units: UnitSystem
): SuggestedRule[] {
	if ((part.retired_at ?? null) !== null) {
		return [];
	}
	return templates
		.filter((template) => !rules.some((rule) => rule.kind === template.kind))
		.map((template) => ({
			template: template.key,
			action: ruleAction(template.kind),
			note: `Suggested ${templateInterval(template, units)}`
		}));
}

/** The services this very part can get a reminder of the user's own for. */
export function ownKinds(
	part: Pick<ComponentDetail, 'type' | 'subtype' | 'retired_at'>,
	types: ComponentTypeEntry[],
	rules: ServiceRule[]
): ServiceKind[] {
	const type = types.find((entry) => entry.key === part.type);
	if (type === undefined || (part.retired_at ?? null) !== null) {
		return [];
	}
	return type.service_kinds.filter(
		(kind) => fits(type, part.subtype ?? null, kind) && !rules.some((rule) => rule.kind === kind)
	);
}

/**
 * Sets up rules, all or none: what was saved, with the way back, or the reason
 * when the server refuses.
 */
export async function setUpRules(wanted: CreateRule[], units: UnitSystem): Promise<Done | string> {
	const made: ServiceRule[] = [];
	const undo = async (): Promise<void> => {
		await Promise.all(
			made.map((rule) =>
				api.DELETE('/v1/service-rules/{id}', { params: { path: { id: rule.id } } })
			)
		);
	};
	for (const body of wanted) {
		const result = await api.POST('/v1/service-rules', { body });
		if (result.data === undefined) {
			await undo();
			const problem = problemOf(result);
			return problem.detail ?? problem.title;
		}
		made.push(result.data);
	}
	const [first] = made;
	return {
		message:
			made.length === 1 && first !== undefined
				? `Reminder set up: ${ruleAction(first.kind).toLowerCase()} every ${ruleInterval(first, units)}`
				: `${String(made.length)} reminders set up`,
		undo
	};
}
