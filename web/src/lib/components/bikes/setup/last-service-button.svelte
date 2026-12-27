<!-- The day a service was last done, for a reminder in the setup of a bike. -->
<script lang="ts">
	import FormError from '#lib/components/ui/form-error.svelte';
	import Calendar from '#lib/components/ui/calendar.svelte';
	import { startOfDay, toDayInput } from '#lib/shared/day.js';
	import { formatShortDate } from '#lib/shared/format.js';
	import { lastServiceProblem, type SetupRule } from '#lib/bikes/setup-rules.js';
	import DayButton from './day-button.svelte';

	/** `rule` is the page's own state: picking a day changes it. */
	let {
		rule = $bindable(),
		title,
		subject,
		class: className
	}: {
		rule: SetupRule;
		/** "Wax every 400 km" */
		title: string;
		/** The part or bike it is for. */
		subject: string;
		class?: string;
	} = $props();

	const now = new Date();
	const wrong = $derived(lastServiceProblem(rule, now));
	const text = $derived(
		rule.lastService === '' ? 'Never' : formatShortDate(startOfDay(rule.lastService), now)
	);
</script>

<DayButton
	{text}
	set={rule.lastService !== ''}
	wrong={wrong !== null}
	label={`${title}, ${subject}, last service: ${text}. Change`}
	title="Last service"
	subtitle={`${title}, ${subject}`}
	class={className}
	onreset={() => {
		rule.lastService = '';
	}}
>
	<Calendar label="Last service" max={toDayInput(now)} bind:value={rule.lastService} />
	{#if wrong !== null}
		<FormError message={wrong} />
	{:else}
		<p class="px-1 text-small text-muted-foreground">
			{rule.lastService === ''
				? 'Pick the day if you know it. Without one, all the part has ridden counts.'
				: `The reminder counts from ${text}.`}
		</p>
	{/if}
</DayButton>
