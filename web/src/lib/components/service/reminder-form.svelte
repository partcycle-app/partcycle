<!--
	Sets up a reminder: one service, then whose interval it uses, the
	manufacturer's, ours or the user's own.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { newReminder, reminderRule, type Reminder } from '#lib/service/reminder.js';
	import { intervalProblem } from '#lib/service/rule-card.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import { kindLabel } from '#lib/service/service.js';
	import { ServiceIcon } from '#lib/components/service-icon/index.js';
	import Chips from '#lib/components/ui/chips.svelte';
	import IntervalChoice from './interval-choice.svelte';

	type RuleTemplate = components['schemas']['RuleTemplate'];
	type ServiceKind = components['schemas']['ServiceKind'];

	let {
		kinds,
		templates,
		types,
		units,
		start = null,
		label,
		save
	}: {
		/** Services to choose from, at least one. */
		kinds: ServiceKind[];
		/** Those for the part, for their intervals. */
		templates: RuleTemplate[];
		types: components['schemas']['ComponentTypeEntry'][];
		units: UnitSystem;
		/** A reminder to change. */
		start?: Reminder | null;
		/** Of the button. */
		label: string;
		/** Says what went wrong, `null` once it is saved. */
		save: (reminder: Reminder) => string | null | Promise<string | null>;
	} = $props();

	let reminder = $state<Reminder>(
		untrack(() => start ?? newReminder(kinds[0] ?? 'check', templates, types, units))
	);

	const saving = new Saving();

	async function submit(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		await saving.submit(async () =>
			reminderRule(reminder, templates, units) === null
				? intervalProblem
				: save($state.snapshot(reminder))
		);
	}
</script>

<form onsubmit={submit} class="flex flex-col gap-5" novalidate>
	<div class="flex flex-col gap-2">
		<p class="px-4 text-small font-medium text-muted-foreground">What should we remind you of?</p>
		<Chips
			label="Service"
			options={kinds.map((value) => ({ value, label: kindLabel(value) }))}
			bind:value={
				() => reminder.kind,
				(kind) => {
					reminder = newReminder(kind, templates, types, units);
					saving.failure = null;
				}
			}
		>
			{#snippet lead(value)}
				<ServiceIcon kind={value} class="size-5 desktop:size-4.5" />
			{/snippet}
		</Chips>
	</div>
	<IntervalChoice bind:reminder {templates} {units} heading="How often?" />
	{#if saving.failure !== null}
		<FormError message={saving.failure} />
	{/if}
	<Button type="submit" size="lg" loading={saving.busy}>{label}</Button>
</form>
