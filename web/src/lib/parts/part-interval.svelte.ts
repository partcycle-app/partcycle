import type { components } from '#lib/api/schema.js';
import { ruleAction } from '#lib/service/status.js';
import { measurementLabels } from '#lib/service/texts.js';
import type { PartView } from './part-page.js';

type ServiceRule = components['schemas']['ServiceRule'];
type Wear = components['schemas']['Wear'];

/** The form open over a part for a value of the user's own: the interval of a rule, or a wear limit. */
export class PartInterval {
	readonly #view: () => PartView;
	#ruleId = $state<string | null>(null);
	#measured = $state<Wear['kind'] | null>(null);

	constructor(view: () => PartView) {
		this.#view = view;
	}

	/** The rule whose interval is being set; showing another part closes the form. */
	readonly rule: ServiceRule | null = $derived.by(
		() => this.#view().rules.find((rule) => rule.id === this.#ruleId) ?? null
	);

	/** What is measured, while its limit is being set. */
	readonly wear: Wear | null = $derived.by(
		() => this.#view().part.wear.find((wear) => wear.kind === this.#measured) ?? null
	);

	/** Title of the open form, `null` if none is. */
	readonly heading: { title: string; subtitle: string } | null = $derived.by(() => {
		const { name } = this.#view().part;
		if (this.rule !== null) {
			return {
				title: 'Your own interval',
				subtitle: `${ruleAction(this.rule.kind)}, ${name}`
			};
		}
		return this.wear === null
			? null
			: { title: 'Your own limit', subtitle: `${measurementLabels[this.wear.kind]}, ${name}` };
	});

	open(ruleId: string): void {
		this.close();
		this.#ruleId = ruleId;
	}

	openLimit(kind: Wear['kind']): void {
		this.close();
		this.#measured = kind;
	}

	close(): void {
		this.#ruleId = null;
		this.#measured = null;
	}
}
