<!--
	Sets up a reminder: one service, then whose interval it uses, the
	manufacturer's, ours or the user's own.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { offline } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { UnitSystem } from '#lib/format.js';
	import { newReminder, reminderChoices, reminderRule, type Reminder } from '#lib/reminder.js';
	import { intervalProblem, kindUnits } from '#lib/rule-card.js';
	import { kindLabel } from '#lib/service.js';
	import { sourceIcons } from '#lib/source-icons.js';
	import Chips from './chips.svelte';
	import IntervalFields from './interval-fields.svelte';
	import RadioRow from './radio-row.svelte';

	type RuleTemplate = components['schemas']['RuleTemplate'];
	type ServiceKind = components['schemas']['ServiceKind'];

	let {
		kinds,
		templates,
		units,
		start = null,
		label,
		save
	}: {
		/** Services to choose from, at least one. */
		kinds: ServiceKind[];
		/** Those for the part, for their intervals. */
		templates: RuleTemplate[];
		units: UnitSystem;
		/** A reminder to change. */
		start?: Reminder | null;
		/** Of the button. */
		label: string;
		/** Says what went wrong, `null` once it is saved. */
		save: (reminder: Reminder) => string | null | Promise<string | null>;
	} = $props();

	const id = $props.id();
	let reminder = $state<Reminder>(
		untrack(() => start ?? newReminder(kinds[0] ?? 'check', templates, units))
	);
	const choices = $derived(reminderChoices(reminder.kind, templates, units));

	let saving = $state(false);
	let failure = $state<string | null>(null);

	async function submit(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (saving) {
			return;
		}
		if (reminderRule(reminder, templates, units) === null) {
			failure = intervalProblem;
			return;
		}
		failure = null;
		saving = true;
		try {
			failure = await save($state.snapshot(reminder));
			if (failure === null) {
				// Stays locked while the form closes.
				return;
			}
		} catch {
			failure = offline.detail ?? offline.title;
		}
		saving = false;
	}

	const heading = 'px-4 text-small font-medium text-muted-foreground';
</script>

<form onsubmit={submit} class="flex flex-col gap-5" novalidate>
	<div class="flex flex-col gap-2">
		<p class={heading}>What should we remind you of?</p>
		<Chips
			label="Service"
			options={kinds.map((value) => ({ value, label: kindLabel(value) }))}
			bind:value={
				() => reminder.kind,
				(kind) => {
					reminder = newReminder(kind, templates, units);
					failure = null;
				}
			}
		/>
	</div>
	{#if choices.length > 1}
		<div class="flex flex-col gap-2">
			<p class={heading}>How often?</p>
			<div role="radiogroup" aria-label="Interval" class="segments">
				{#each choices as { source, label: title, note, value } (source)}
					<RadioRow
						name={`${id}-source`}
						value={source}
						bind:group={reminder.source}
						icon={sourceIcons[source]}
						{title}
						{note}
						figure={value ?? undefined}
					/>
				{/each}
			</div>
		</div>
	{/if}
	{#if reminder.source === 'own'}
		{#key reminder.kind}
			<IntervalFields kind={reminder.kind} {units} bind:texts={reminder.texts} />
		{/key}
	{/if}
	<p class="px-4 text-small text-muted-foreground">
		{#if reminder.source === 'own' && kindUnits(reminder.kind).length > 1}
			Whichever is reached first counts.
		{/if}
		Counts everything the part has ridden, or from the last service you log.
	</p>
	{#if failure !== null}
		<FormError message={failure} />
	{/if}
	<Button type="submit" size="lg" loading={saving}>{label}</Button>
</form>
