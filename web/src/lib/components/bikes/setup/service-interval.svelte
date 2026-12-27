<!-- How often to be reminded of one service, in the window of `remind-field`. -->
<script lang="ts">
	import { onMount, untrack } from 'svelte';
	import type { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import BackHeader from '#lib/components/ui/back-header.svelte';
	import FormError from '#lib/components/ui/form-error.svelte';
	import IntervalChoice from '#lib/components/service/interval-choice.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { ruleAction } from '#lib/service/status.js';
	import { newReminder, reminderRule, type Reminder } from '#lib/service/reminder.js';
	import { intervalProblem } from '#lib/service/rule-card.js';
	import type { SetupPart } from '#lib/bikes/setup.js';
	import type { SetupService } from '#lib/bikes/setup-rules.js';

	let {
		setup,
		part,
		service,
		subject,
		back
	}: {
		setup: BikeSetup;
		/** `null` for the bike itself. */
		part: SetupPart | null;
		/** Fixed: another one needs a window of its own. */
		service: SetupService;
		/** Name of the part or the bike. */
		subject: string;
		/** To the list of services. */
		back: () => void;
	} = $props();

	const id = $props.id();
	const templates = $derived(setup.templatesFor(part));
	let reminder = $state<Reminder>(
		untrack(() =>
			service.rule === null
				? newReminder(service.kind, templates, setup.types, setup.units)
				: $state.snapshot(service.rule.reminder)
		)
	);
	let failure = $state<string | null>(null);
	let form: HTMLFormElement | undefined = $state();

	onMount(() => {
		form?.querySelector<HTMLInputElement>('input:checked, input:not([type="radio"])')?.focus();
	});

	function submit(event: SubmitEvent): void {
		event.preventDefault();
		if (reminderRule(reminder, templates, setup.units) === null) {
			failure = intervalProblem;
			return;
		}
		setup.remind(part, $state.snapshot(reminder), null);
		back();
	}

	/** Saves the interval; without this the page would save the bike. */
	function onkeydown(event: KeyboardEvent): void {
		if (event.key === 'Enter' && (event.ctrlKey || event.metaKey) && !event.isComposing) {
			event.preventDefault();
			event.stopPropagation();
			form?.requestSubmit();
		}
	}
</script>

<div role="presentation" class="flex flex-col gap-3" {onkeydown}>
	<BackHeader
		id={`${id}-title`}
		title={ruleAction(service.kind)}
		note={subject}
		{back}
		class="pl-3"
	/>
	<form
		bind:this={form}
		aria-labelledby={`${id}-title`}
		class="flex flex-col gap-3 [&_.segments>*]:bg-raised"
		novalidate
		onsubmit={submit}
	>
		<IntervalChoice bind:reminder {templates} units={setup.units} />
		{#if failure !== null}
			<FormError message={failure} />
		{/if}
		<Button type="submit" variant="tonal" class="min-w-24 self-end">Done</Button>
	</form>
</div>
