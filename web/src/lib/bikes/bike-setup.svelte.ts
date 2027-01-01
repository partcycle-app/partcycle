import type { components } from '#lib/api/schema.js';
import type { UnitSystem } from '#lib/shared/format.js';
import { findItem, makeFields, type Make } from '#lib/parts/make.js';
import { makeOf } from '#lib/parts/part-name.js';
import { keepOffered, templatesFor } from '#lib/service/part-templates.js';
import { reminderKinds, type Reminder } from '#lib/service/reminder.js';
import { isAdded, isEmpty, otherSide, setupParts, startProblem, type SetupPart } from './setup.js';
import {
	buildRequest,
	excludes,
	keepRules,
	lastServiceProblem,
	ruleTitle,
	setupRule,
	setupRules,
	type SetupRule,
	type SetupService
} from './setup-rules.js';

type Schemas = components['schemas'];

/** What the setup of a bike starts from. */
export interface SetupCatalog {
	builds: Schemas['CatalogBuild'][];
	templates: Schemas['RuleTemplate'][];
	types: Schemas['ComponentTypeEntry'][];
	/** What brand and model of a part can be. */
	catalog: Schemas['CatalogItem'][];
}

/** A reminder from before a change, and whether it used the usual interval. */
interface KnownRule {
	rule: SetupRule;
	usual: boolean;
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
	readonly #known: Record<string, KnownRule> = {};

	constructor(catalog: SetupCatalog, units: UnitSystem, buildId: string | undefined) {
		this.#catalog = catalog;
		this.units = units;
		if (buildId !== undefined) {
			this.choose(buildId);
		}
	}

	/** Every component type, for what fits and the units of its services. */
	get types(): Schemas['ComponentTypeEntry'][] {
		return this.#catalog.types;
	}

	/** What brand and model are suggested from. */
	get catalog(): Schemas['CatalogItem'][] {
		return this.#catalog.catalog;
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
		this.#change(() => {
			this.#left[this.buildId] = this.parts;
			this.buildId = buildId;
			this.parts = this.#left[buildId] ?? setupParts(build, this.catalog);
		});
	}

	/**
	 * Says what a part is. Its reminders follow: those with the usual interval
	 * take the one that is usual for this brand and model.
	 */
	setMake(part: SetupPart, make: Make): void {
		this.#change(() => {
			part.make = make;
			part.subtype = findItem(this.catalog, part.type, make)?.subtype ?? part.built.subtype;
		});
	}

	/** Brand and model of a part as they are saved; empty without them. */
	makeOf({ type, make }: SetupPart): string {
		return makeOf(makeFields(this.catalog, type, make));
	}

	/** The same part on the other side, as long as only that one has a brand or model. */
	sameAs(part: SetupPart): SetupPart | null {
		const other = isEmpty(part.make) ? otherSide(part, this.parts) : null;
		return other !== null && !isEmpty(other.make) && this.added.includes(other) ? other : null;
	}

	/** Changes the parts, and offers the reminders that fit them then. */
	#change(change: () => void): void {
		// Those that do not fit wait for parts that they do.
		for (const rule of this.#rules) {
			const usual = this.#templateOf(rule)?.interval_source === rule.reminder.source;
			this.#known[rule.key] = { rule, usual };
		}
		change();
		const { types } = this.#catalog;
		const all = this.parts.map((part) => ({ ...part, selected: true }));
		const fresh = setupRules(all, (part) => this.templatesFor(part), types, this.units);
		const before = Object.values(this.#known).map(({ rule }) => rule);
		this.#rules = keepRules(fresh, before, this.parts, types).map((rule) => {
			const suggested = fresh.find(({ key }) => key === rule.key);
			return suggested !== undefined && this.#known[rule.key]?.usual === true
				? { ...rule, reminder: suggested.reminder }
				: { ...rule, reminder: keepOffered(rule.reminder, this.#templatesAt(rule.part)) };
		});
	}

	#templatesAt(path: string | null): Schemas['RuleTemplate'][] {
		return this.templatesFor(this.parts.find((p) => p.path === path) ?? null);
	}

	#templateOf({ part, reminder }: SetupRule): Schemas['RuleTemplate'] | undefined {
		return this.#templatesAt(part).find((template) => template.kind === reminder.kind);
	}

	/** The reminders on offer for a part, `null` for the bike itself. */
	rulesOf(part: SetupPart | null): SetupRule[] {
		return this.rules.filter((rule) => rule.part === (part?.path ?? null));
	}

	templatesFor(part: SetupPart | null): Schemas['RuleTemplate'][] {
		const { templates, catalog } = this.#catalog;
		return part === null
			? templatesFor(templates, 'bike', null, '')
			: templatesFor(
					templates,
					part.type,
					findItem(catalog, part.type, part.make),
					this.makeOf(part)
				);
	}

	/** "Wax every 400 km" */
	titleOf(rule: SetupRule): string {
		return ruleTitle(rule, this.#templatesAt(rule.part), this.units);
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

	#isUsual(rule: SetupRule): boolean {
		return this.#templateOf(rule) !== undefined;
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
		const { templates, catalog } = this.#catalog;
		return buildRequest(this.buildId, this.parts, this.rules, templates, catalog, this.units);
	}
}
