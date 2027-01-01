<!-- What comes up on a part: its rules, what is measured, and reminders it could have. -->
<script lang="ts">
	import { ServiceIcon } from '#lib/components/service-icon/index.js';
	import RuleCard from '#lib/components/service/rule-card.svelte';
	import type { PartView } from '#lib/parts/part-page.js';
	import type { PartInterval } from '#lib/parts/part-interval.svelte.js';
	import { ruleTasks } from '#lib/parts/part.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { actionLinks, type OnAction } from './action-link.js';
	import SetUpLink from './set-up-link.svelte';
	import WearCard from './wear-card.svelte';

	let {
		view,
		interval,
		units,
		now,
		dense = false,
		onaction
	}: {
		view: PartView;
		/** Opens the form for an interval or a limit of the user's own. */
		interval: PartInterval;
		units: UnitSystem;
		now: Date;
		/** In a pane. */
		dense?: boolean;
		onaction?: OnAction;
	} = $props();

	const part = $derived(view.part);
	const link = $derived(actionLinks(part.id, onaction));
	const tasks = $derived(ruleTasks(view.rules).map((task) => ({ id: task.rule.id, ...task })));
	/**
	 * Rules and what is measured in one list, so that a card stays open when it
	 * moves: a part that is worn out comes before any service on it.
	 */
	const cards = $derived.by(() => {
		const wear = part.wear.map((entry) => ({ id: entry.kind, wear: entry }));
		const worn = wear.filter((entry) => entry.wear.worn && part.retired_at === null);
		return [...worn, ...tasks, ...wear.filter((entry) => !worn.includes(entry))];
	});

	/** Of what is not offered right above, the first. */
	const other = $derived(
		view.reminderKinds.find((kind) => !view.suggested.some((s) => s.kind === kind)) ?? null
	);

	/** Opens the form for a reminder in place, where there is a pane for it. */
	const opens = (kind: string | null) =>
		onaction &&
		(() => {
			onaction('remind', kind);
		});
</script>

{#if cards.length + view.suggested.length + view.reminderKinds.length > 0}
	<div class="segments">
		{#each cards as card, index (card.id)}
			{#if 'wear' in card}
				<WearCard
					{part}
					wear={card.wear}
					{units}
					{now}
					{dense}
					filled={index === 0 && card.wear.worn && part.retired_at === null}
					measure={link('service', 'measure')}
					swap={part.mount === null ? null : link('swap')}
					onown={() => {
						interval.openLimit(card.wear.kind);
					}}
				/>
			{:else}
				{const { rule, status, action } = $derived(card)}
				{const log = $derived(link(action.sheet, action.kind))}
				{const pushBack = $derived(link('service', rule.kind, true))}
				<RuleCard
					{rule}
					{action}
					{units}
					{now}
					partName={part.name}
					product={view.inUse[rule.kind] ?? null}
					filled={index === 0 && status === 'due'}
					{log}
					{pushBack}
					onown={() => {
						interval.open(rule.id);
					}}
				/>
			{/if}
		{/each}
		{#each view.suggested as { kind, action, note } (kind)}
			<div class="flex min-h-row-dense items-center gap-3 py-1.5 pr-1 pl-4">
				<ServiceIcon {kind} />
				<span class="min-w-0 flex-1">
					<span class="block font-medium">{action}</span>
					<span class="block text-small text-muted-foreground">{note}</span>
				</span>
				<SetUpLink
					id={part.id}
					{kind}
					label={`Set up reminder: ${action}, ${part.name}`}
					onopen={opens(kind)}
					class="flex-none"
				/>
			</div>
		{/each}
		{#if view.reminderKinds.length > 0}
			<div class="flex min-h-row-dense items-center gap-3 py-1.5 pr-1 pl-4">
				<span class="min-w-0 flex-1">
					<span class="block font-medium">
						{tasks.length === 0 ? 'No reminder yet' : 'Another reminder'}
					</span>
					<span class="block text-small text-muted-foreground">
						Pick the service and interval
					</span>
				</span>
				<SetUpLink
					id={part.id}
					kind={other}
					text="Add"
					label={`Add reminder, ${part.name}`}
					onopen={opens(other)}
					class="flex-none"
				/>
			</div>
		{/if}
	</div>
{/if}
