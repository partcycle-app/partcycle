import type { components } from '#lib/api/schema.js';
import { ruleAction } from '#lib/service/status.js';
import type { PartView } from './part-page.js';

type ServiceRule = components['schemas']['ServiceRule'];

/** The form open over a part for the user's own interval of a rule. */
export class PartInterval {
	readonly #view: () => PartView;
	#ruleId = $state<string | null>(null);

	constructor(view: () => PartView) {
		this.#view = view;
	}

	/** The rule whose interval is being set; showing another part closes the form. */
	readonly rule: ServiceRule | null = $derived.by(
		() => this.#view().rules.find((rule) => rule.id === this.#ruleId) ?? null
	);

	/** Title of the open form, `null` if none is. */
	readonly heading: { title: string; subtitle: string } | null = $derived.by(() =>
		this.rule === null
			? null
			: {
					title: 'Your own interval',
					subtitle: `${ruleAction(this.rule.kind)}, ${this.#view().part.name}`
				}
	);

	open(ruleId: string): void {
		this.#ruleId = ruleId;
	}

	close(): void {
		this.#ruleId = null;
	}
}
