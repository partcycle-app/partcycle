import { api, offline, problemOf } from './api/client.js';
import type { Problem } from './api/problem.js';
import type { components } from './api/schema';
import type { UnitSystem } from './format.js';
import { ruleAction } from './garage.js';
import { ruleInterval } from './part.js';
import type { Done, Undo } from './service.js';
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
 * why not. Throws without a connection, as long as nothing was saved.
 */
export async function setUpRules(wanted: CreateRule[], units: UnitSystem): Promise<Done | string> {
	const made: ServiceRule[] = [];
	for (const body of wanted) {
		let problem: Problem;
		try {
			const result = await api.POST('/v1/service-rules', { body });
			if (result.data !== undefined) {
				made.push(result.data);
				continue;
			}
			problem = problemOf(result);
		} catch (error) {
			if (made.length === 0) {
				throw error;
			}
			problem = offline;
		}
		const left = await removeRules(made);
		const reason = problem.detail ?? problem.title;
		return left === 0
			? reason
			: `Only ${String(left)} of ${String(wanted.length)} reminders set up. ${reason}`;
	}
	const [first] = made;
	return {
		message:
			made.length === 1 && first !== undefined
				? `Reminder set up: ${ruleAction(first.kind).toLowerCase()} every ${ruleInterval(first, units)}`
				: `${String(made.length)} reminders set up`,
		undo: () => undoRules(made)
	};
}

const removeRule = (rule: ServiceRule) =>
	api.DELETE('/v1/service-rules/{id}', { params: { path: { id: rule.id } } });

const isGone = ({ response }: { response: Response }): boolean =>
	response.ok || response.status === 404;

/** Removes rules; says how many are still there. */
async function removeRules(rules: ServiceRule[]): Promise<number> {
	const results = await Promise.allSettled(rules.map(removeRule));
	return results.filter((r) => r.status === 'rejected' || !isGone(r.value)).length;
}

/** The answer that counts: the first that failed, else any. */
async function undoRules(rules: ServiceRule[]): ReturnType<Undo> {
	const results = await Promise.all(rules.map(removeRule));
	const answer = results.find((result) => !isGone(result)) ?? results[0];
	if (answer === undefined) {
		throw new Error('No rules to remove');
	}
	return answer;
}
