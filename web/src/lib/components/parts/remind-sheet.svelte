<!-- Sets up a reminder for a part: the service, then whose interval it uses. -->
<script lang="ts">
	import { untrack } from 'svelte';
	import type { components } from '#lib/api/schema.js';
	import ReminderForm from '#lib/components/service/reminder-form.svelte';
	import { newReminder, reminderRule, type Reminder } from '#lib/service/reminder.js';
	import { intervalProblem } from '#lib/service/rule-card.js';
	import { setUpRules } from '#lib/service/suggested-rules.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import type { Done } from '#lib/shared/undo.js';

	type Schemas = components['schemas'];

	let {
		id,
		kinds,
		templates,
		types,
		requested,
		units,
		ondone
	}: {
		/** The part. */
		id: string;
		/** Services it can get a reminder for, at least one. */
		kinds: Schemas['ServiceKind'][];
		/** Intervals for this very part. */
		templates: Schemas['RuleTemplate'][];
		types: Schemas['ComponentTypeEntry'][];
		/** The service to start with; without one, a usual one. */
		requested: string | null;
		units: UnitSystem;
		ondone: (done: Done) => void;
	} = $props();

	const start = untrack(() => {
		const kind =
			kinds.find((k) => k === requested) ??
			kinds.find((k) => templates.some((template) => template.kind === k));
		return kind === undefined ? null : newReminder(kind, templates, types, units);
	});

	/** Says what went wrong. */
	async function save(reminder: Reminder): Promise<string | null> {
		const rule = reminderRule(reminder, templates, units);
		if (rule === null) {
			return intervalProblem;
		}
		const done = await setUpRules([{ component_id: id, ...rule }], units);
		if (typeof done === 'string') {
			return done;
		}
		ondone(done);
		return null;
	}
</script>

<ReminderForm {kinds} {templates} {types} {units} {start} label="Set up reminder" {save} />
