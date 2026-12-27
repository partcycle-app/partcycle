<!-- The user's own interval for a rule of a part, or another reminder for it. -->
<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { showDone } from '#lib/components/service/done.js';
	import OwnIntervalForm from '#lib/components/service/own-interval-form.svelte';
	import ReminderForm from '#lib/components/service/reminder-form.svelte';
	import type { PartView } from '#lib/parts/part-page.js';
	import type { PartReminding } from '#lib/parts/part-reminding.svelte.js';
	import { reminderRule, type Reminder } from '#lib/service/reminder.js';
	import { intervalProblem } from '#lib/service/rule-card.js';
	import { setUpRules } from '#lib/service/suggested-rules.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import type { Done } from '#lib/shared/undo.js';

	let {
		view,
		reminding,
		units,
		now
	}: { view: PartView; reminding: PartReminding; units: UnitSystem; now: Date } = $props();

	async function saved(done: Done): Promise<void> {
		showDone(done);
		await refreshAll();
		reminding.close();
	}

	/** Sets up another reminder; says what went wrong. */
	async function remind(reminder: Reminder): Promise<string | null> {
		const rule = reminderRule(reminder, view.templates, units);
		if (rule === null) {
			return intervalProblem;
		}
		const done = await setUpRules([{ component_id: view.part.id, ...rule }], units);
		if (typeof done === 'string') {
			return done;
		}
		await saved(done);
		return null;
	}
</script>

{#if reminding.editing !== null}
	<OwnIntervalForm
		rule={reminding.editing}
		types={view.types}
		{units}
		{now}
		ondone={(done: Done) => void saved(done)}
	/>
{:else}
	<ReminderForm
		kinds={view.reminderKinds}
		templates={view.templates}
		types={view.types}
		{units}
		label="Set up reminder"
		save={remind}
	/>
{/if}
