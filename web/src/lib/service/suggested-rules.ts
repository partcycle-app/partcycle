import { refreshAll } from '$app/navigation';
import { ask } from '#lib/api/ask.js';
import { api } from '#lib/api/client.js';
import type { components } from '#lib/api/schema.js';
import type { UnitSystem } from '#lib/shared/format.js';
import { ruleAction } from './status.js';
import { ruleInterval, templateInterval } from './texts.js';
import { settleToasts } from '#lib/shared/toast.svelte.js';
import { type Done, removeAll } from '#lib/shared/undo.js';

type RuleTemplate = components['schemas']['RuleTemplate'];
type CreateRule = components['schemas']['CreateRule'];
type ServiceKind = components['schemas']['ServiceKind'];

/** A reminder that a part could have, but has not. */
export interface SuggestedRule {
	kind: ServiceKind;
	/** "Wax" */
	action: string;
	/** "Suggested every 400 km" */
	note: string;
}

/** What the templates for this very part offer that it has no rule for. */
export function suggestedRules(
	templates: RuleTemplate[],
	/** The services it can still get a reminder for. */
	kinds: ServiceKind[],
	units: UnitSystem
): SuggestedRule[] {
	return templates
		.filter((template) => kinds.includes(template.kind))
		.map((template) => ({
			kind: template.kind,
			action: ruleAction(template.kind),
			note: `Suggested ${templateInterval(template, units)}`
		}));
}

/**
 * Sets up rules, all or none: what was saved, with the way back, or the reason
 * why not. The page then shows which are there now.
 */
export async function setUpRules(wanted: CreateRule[], units: UnitSystem): Promise<Done | string> {
	// A rule being removed still takes the place of a new one for the same service.
	await settleToasts();
	const answer = await ask(api.POST('/v1/service-rules/batch', { body: { rules: wanted } }));
	if (!answer.ok) {
		// Without a connection there would be an error page instead.
		if (answer.problem.status !== 0) {
			await refreshAll();
		}
		return answer.message;
	}
	const made = answer.data.items;
	const [first] = made;
	return {
		message:
			made.length === 1 && first !== undefined
				? `Reminder set up: ${ruleAction(first.kind).toLowerCase()} every ${ruleInterval(first, units)}`
				: `${String(made.length)} reminders set up`,
		undo: () =>
			removeAll(
				made.map(({ id }) => api.DELETE('/v1/service-rules/{id}', { params: { path: { id } } }))
			)
	};
}
