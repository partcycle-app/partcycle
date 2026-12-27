import type { components } from '#lib/api/schema.js';
import { ruleAction } from '#lib/service/status.js';
import type { PartView } from './part-page.js';

type ServiceRule = components['schemas']['ServiceRule'];

/** The form open over a part: its own interval for a rule, or another reminder. */
export class PartReminding {
	readonly #view: () => PartView;
	/** The rule whose own interval is being set. */
	#editingId = $state<string | null>(null);
	/** The part that gets another reminder; showing another part closes the form. */
	#addingTo = $state<string | null>(null);

	constructor(view: () => PartView) {
		this.#view = view;
	}

	/** The rule whose own interval is being set, `null` for another reminder. */
	readonly editing: ServiceRule | null = $derived.by(
		() => this.#view().rules.find((rule) => rule.id === this.#editingId) ?? null
	);

	/** Title of the open form, `null` if none is. */
	readonly heading: { title: string; subtitle: string } | null = $derived.by(() => {
		const { part, reminderKinds } = this.#view();
		if (this.editing !== null) {
			return {
				title: 'Your own interval',
				subtitle: `${ruleAction(this.editing.kind)}, ${part.name}`
			};
		}
		return this.#addingTo === part.id && reminderKinds.length > 0
			? { title: 'Add reminder', subtitle: part.name }
			: null;
	});

	setInterval(ruleId: string): void {
		this.#editingId = ruleId;
	}

	add(): void {
		this.#addingTo = this.#view().part.id;
	}

	close(): void {
		this.#editingId = null;
		this.#addingTo = null;
	}
}
