<!-- Whose interval a reminder uses: the manufacturer's, ours or the user's own. -->
<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { reminderChoices, type Reminder } from '#lib/service/reminder.js';
	import { kindUnits } from '#lib/service/rule-card.js';
	import { sourceIcons } from '#lib/service/source-icons.js';
	import IntervalFields from './interval-fields.svelte';
	import RadioRow from '#lib/components/ui/radio-row.svelte';

	let {
		reminder = $bindable(),
		templates,
		units,
		heading
	}: {
		reminder: Reminder;
		/** Those for the part, for their intervals. */
		templates: components['schemas']['RuleTemplate'][];
		units: UnitSystem;
		/** Above the choices, where there is more than one. */
		heading?: string;
	} = $props();

	const id = $props.id();
	const choices = $derived(reminderChoices(reminder.kind, templates, units));
</script>

{#if choices.length > 1}
	<div class="flex flex-col gap-2">
		{#if heading !== undefined}
			<p class="px-4 text-small font-medium text-muted-foreground">{heading}</p>
		{/if}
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
