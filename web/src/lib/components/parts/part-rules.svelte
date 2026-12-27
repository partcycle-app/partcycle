<!-- What comes up on a part: its rules, what is measured, and reminders it could have. -->
<script lang="ts">
	import RuleCard from '#lib/components/service/rule-card.svelte';
	import { RemainingValue } from '#lib/components/status/index.js';
	import type { PartView } from '#lib/parts/part-page.js';
	import type { PartInterval } from '#lib/parts/part-interval.svelte.js';
	import { ruleTasks, wearRow } from '#lib/parts/part.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { cn } from '#lib/utils.js';
	import { actionLinks, type OnAction } from './action-link.js';
	import SetUpLink from './set-up-link.svelte';

	let {
		view,
		interval,
		units,
		now,
		dense = false,
		onaction
	}: {
		view: PartView;
		/** Opens the form for an interval of the user's own. */
		interval: PartInterval;
		units: UnitSystem;
		now: Date;
		/** In a pane. */
		dense?: boolean;
		onaction?: OnAction;
	} = $props();

	const part = $derived(view.part);
	const link = $derived(actionLinks(part.id, onaction));
	const tasks = $derived(ruleTasks(view.rules));
	const wear = $derived(
		part.wear.flatMap((entry) => {
			const row = wearRow(entry, now);
			return row === null ? [] : [{ ...row, kind: entry.kind }];
		})
	);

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

	const row = $derived(
		cn('flex items-center gap-3.5 px-4 py-2.5 hover:bg-raised', dense && 'desktop:min-h-row-dense')
	);
</script>

{#if tasks.length + wear.length + view.suggested.length + view.reminderKinds.length > 0}
	<div class="segments">
		{#each tasks as { rule, status, action }, index (rule.id)}
			{const log = $derived(link(action.sheet, action.kind))}
			{const pushBack = $derived(link('service', rule.kind, true))}
			<RuleCard
				{rule}
				{action}
				{units}
				{now}
				partName={part.name}
				wax={rule.kind === 'wax' ? view.wax : null}
				filled={index === 0 && status === 'due'}
				{log}
				{pushBack}
				onown={() => {
					interval.open(rule.id);
				}}
			/>
		{/each}
		{#each wear as entry (entry.kind)}
			<a {...link('service', 'measure')} class={row}>
				<span class="min-w-0 flex-1">
					<span class="block font-medium">{entry.label}</span>
					<span class="block text-small text-muted-foreground">{entry.note}</span>
				</span>
				<RemainingValue status={entry.status} value={entry.value} left={entry.left} />
			</a>
		{/each}
		{#each view.suggested as { kind, action, note } (kind)}
			<div class="flex min-h-row-dense items-center gap-3 py-1.5 pr-1 pl-4">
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
