import type { components } from './api/schema';
import type { UnitSystem } from './format';
import {
	buildRequest,
	isAdded,
	keepRules,
	lastServiceProblem,
	setupParts,
	setupRules,
	startProblem,
	type SetupPart,
	type SetupRule
} from './setup';

type Schemas = components['schemas'];

/** What the setup of a bike starts from. */
export interface SetupCatalog {
	builds: Schemas['CatalogBuild'][];
	templates: Schemas['RuleTemplate'][];
	types: Schemas['ComponentTypeEntry'][];
}

/**
 * The parts and reminders picked for a bike, in steps on a phone or on one
 * page on wide screens. Nothing that was changed gets lost on the way: not
 * with another kind of bike, not with a part unticked for a moment.
 */
export class BikeSetup {
	buildId = $state('');
	parts = $state<SetupPart[]>([]);
	#rules = $state<SetupRule[]>([]);

	/** Parts that are added: ticked, and so is what they hang on. */
	readonly added = $derived(this.parts.filter((part) => isAdded(part, this.parts)));
	/** The reminders on offer: those of the added parts and of the bike itself. */
	readonly rules = $derived(
		this.#rules.filter((rule) => rule.part === null || this.added.some((p) => p.path === rule.part))
	);
	readonly ticked = $derived(this.rules.filter((rule) => rule.selected).length);

	readonly #catalog: SetupCatalog;
	readonly #units: UnitSystem;
	/** Parts of the kinds looked at before, and every reminder so far. */
	readonly #left: Record<string, SetupPart[]> = {};
	readonly #known: Record<string, SetupRule> = {};

	constructor(catalog: SetupCatalog, units: UnitSystem, buildId: string | undefined) {
		this.#catalog = catalog;
		this.#units = units;
		if (buildId !== undefined) {
			this.choose(buildId);
		}
	}

	/** The build of the chosen kind of bike. */
	get build(): Schemas['CatalogBuild'] | undefined {
		return this.#catalog.builds.find((build) => build.id === this.buildId);
	}

	choose(buildId: string): void {
		const build = this.#catalog.builds.find((b) => b.id === buildId);
		if (build === undefined || buildId === this.buildId) {
			return;
		}
		this.#left[this.buildId] = this.parts;
		this.buildId = buildId;
		this.parts = this.#left[buildId] ?? setupParts(build);
		const all = this.parts.map((part) => ({ ...part, selected: true }));
		const { templates, types } = this.#catalog;
		const fresh = setupRules(all, templates, types, this.#units);
		// Those that this kind does not have wait for the one that does.
		for (const rule of this.#rules) {
			this.#known[rule.key] = rule;
		}
		this.#rules = keepRules(fresh, Object.values(this.#known));
	}

	/** What keeps the parts from being added, `null` for nothing. */
	partsProblem(now: Date): string | null {
		return this.added.some((part) => startProblem(part, this.#units, now) !== null)
			? 'Check the marked part.'
			: null;
	}

	/** What keeps the reminders from being set up, `null` for nothing. */
	rulesProblem(now: Date): string | null {
		return this.rules.some((rule) => lastServiceProblem(rule, now) !== null)
			? 'Check the marked reminder.'
			: null;
	}

	request(): ReturnType<typeof buildRequest> {
		return buildRequest(this.buildId, this.parts, this.rules, this.#units);
	}
}
