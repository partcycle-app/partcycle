<!-- Row of a sheet for when it happened: today (now) by default, a calendar on request. -->
<script lang="ts">
	import { CalendarBlankIcon } from 'phosphor-svelte';
	import MomentField from '#lib/components/day/moment-field.svelte';
	import { momentProblem, toLocalInput } from '#lib/service.js';

	/** `null` = now; otherwise a `datetime-local` value. */
	let { value = $bindable() }: { value: string | null } = $props();

	const now = toLocalInput(new Date());
	const problem = $derived(value === null ? null : momentProblem(value, new Date()));
</script>

<MomentField
	label="Date"
	about="When was it done?"
	none="Today"
	icon={CalendarBlankIcon}
	start={now}
	max={now}
	{problem}
	resets
	bind:value
/>
