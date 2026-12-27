import type { components } from '#lib/api/schema.js';
import type { UnitSystem } from '#lib/shared/format.js';
import { reminderKinds, type Reminder } from '#lib/service/reminder.js';
import { isAdded, setupParts, startProblem, type SetupPart } from './setup.js';
import {
	buildRequest,
	excludes,
	keepRules,
	lastServiceProblem,
	ruleTitle,
	setupRule,
	setupRules,
	templatesOf,
	type SetupRule,
	type SetupService
} from './setup-rules.js';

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

	/** The reminders with a usual interval. */
	readonly usual = $derived(this.rules.filter((rule) => this.#isUsual(rule)));
	/** Whether no more of the usual reminders can be ticked. */
	readonly usualTicked = $derived(
		this.usual.length > 0 && this.usual.every((rule) => rule.selected || this.#isOut(rule))
	);

	readonly #catalog: SetupCatalog;
	readonly units: UnitSystem;
	/** Parts of the kinds looked at before, and every reminder so far. */
	readonly #left: Record<string, SetupPart[]> = {};
	readonly #known: Record<string, SetupRule> = {};

	constructor(catalog: SetupCatalog, units: UnitSystem, buildId: string | undefined) {
		this.#catalog = catalog;
		this.units = units;
		if (buildId !== undefined) {
			this.choose(buildId);
		}
	}

	/** The build of the chosen kind of bike. */
	/** Every component type, for what fits and the units of its services. */
	get types(): Schemas['ComponentTypeEntry'][] {
		return this.#catalog.types;
	}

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
		const fresh = setupRules(all, templates, types, this.units);
		// Those that this kind does not have wait for the one that does.
		for (const rule of this.#rules) {
			this.#known[rule.key] = rule;
		}
		this.#rules = keepRules(fresh, Object.values(this.#known), this.parts, types);
	}

	/** The reminders on offer for a part, `null` for the bike itself. */
	rulesOf(part: SetupPart | null): SetupRule[] {
		return this.rules.filter((rule) => rule.part === (part?.path ?? null));
	}

	templatesFor(part: SetupPart | null): Schemas['RuleTemplate'][] {
		return templatesOf(part?.type ?? 'bike', this.#catalog.templates);
	}

	/** "Wax every 400 km" */
	titleOf(rule: SetupRule): string {
		const part = this.parts.find((p) => p.path === rule.part) ?? null;
		return ruleTitle(rule, this.templatesFor(part), this.units);
	}

	/** The services that a part can still get a reminder for, or `changing` can become. */
	kindsFor(part: SetupPart, changing: SetupRule | null = null): Schemas['ServiceKind'][] {
		const taken = this.rulesOf(part).filter((rule) => rule.selected && rule !== changing);
		return reminderKinds(
			part,
			this.#catalog.types,
			taken.map((rule) => rule.reminder.kind)
		);
	}

	/** All services that a part can get a reminder for, the usual ones first. */
	servicesOf(part: SetupPart | null): SetupService[] {
		const rules = this.rulesOf(part);
		const kinds =
			part === null
				? rules.map((rule) => rule.reminder.kind)
				: reminderKinds(part, this.#catalog.types, []);
		const templates = this.templatesFor(part);
		const services = kinds.map((kind) => ({
			kind,
			usual: templates.some((template) => template.kind === kind),
			rule: rules.find((rule) => rule.reminder.kind === kind) ?? null
		}));
		return [...services.filter((s) => s.usual), ...services.filter((s) => !s.usual)];
	}

	/** Ticks a reminder, or not. What cannot go with it is unticked. */
	tick(rule: SetupRule, selected: boolean): void {
		rule.selected = selected;
		if (selected) {
			for (const other of this.#rules.filter((r) => excludes(rule, r))) {
				other.selected = false;
			}
		}
	}

	tickUsual(): void {
		for (const rule of this.usual) {
			if (!this.#isOut(rule)) {
				this.tick(rule, true);
			}
		}
	}

	untickAll(): void {
		for (const rule of this.rules) {
			this.tick(rule, false);
		}
	}

	#isUsual({ part: path, reminder }: SetupRule): boolean {
		const part = this.parts.find((p) => p.path === path) ?? null;
		return this.templatesFor(part).some((template) => template.kind === reminder.kind);
	}

	/** Another reminder is ticked that this one cannot go with. */
	#isOut(rule: SetupRule): boolean {
		return this.rules.some((other) => other.selected && excludes(rule, other));
	}

	/** Sets up a reminder for a part, or the bike itself (`null`), in place of `changing` if there is one. */
	remind(part: SetupPart | null, reminder: Reminder, changing: SetupRule | null): void {
		const fresh = setupRule(part, reminder);
		if (changing !== null && changing.key !== fresh.key) {
			changing.selected = false;
		}
		if (!this.#rules.some((rule) => rule.key === fresh.key)) {
			this.#rules.push(fresh);
		}
		const rule = this.#rules.find(({ key }) => key === fresh.key);
		if (rule !== undefined) {
			rule.reminder = reminder;
			this.tick(rule, true);
		}
	}

	/** What keeps the parts from being added, `null` for nothing. */
	partsProblem(now: Date): string | null {
		return this.added.some((part) => startProblem(part, this.units, now) !== null)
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
		return buildRequest(this.buildId, this.parts, this.rules, this.#catalog.templates, this.units);
	}
}
