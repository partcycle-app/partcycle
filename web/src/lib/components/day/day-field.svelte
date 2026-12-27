<!-- A day as a row of a form: what it is, the day, and our calendar behind it. -->
<script lang="ts">
	import Calendar from '#lib/components/ui/calendar.svelte';
	import { startOfDay, toDayInput } from '#lib/shared/day.js';
	import { formatShortDate } from '#lib/shared/format.js';
	import DayRow from './day-row.svelte';
	import DayWindow from './day-window.svelte';

	let {
		value = $bindable(),
		label,
		about,
		none = 'Pick a day',
		usual,
		describedby
	}: {
		/** As in a date input, empty for none. */
		value: string;
		/** What the day is, e.g. "Mounted on". */
		label: string;
		/** What it is for, e.g. the part's name. */
		about: string;
		/** Shown without a day. */
		none?: string;
		/** The day that "Reset" goes back to; without it there is no such button. */
		usual?: string;
		/** Id of the text that explains it. */
		describedby?: string;
	} = $props();

	const now = new Date();
	const text = $derived(value === '' ? none : formatShortDate(startOfDay(value), now));
</script>

<!-- One element, as a row of a segmented list is. -->
<div>
	<DayWindow
		title={label}
		subtitle={about}
		align="end"
		set={value !== usual}
		onreset={usual === undefined
			? undefined
			: () => {
					value = usual;
				}}
	>
		{#snippet trigger(props: Record<string, unknown>, open: boolean)}
			<DayRow {...props} {label} {text} {open} empty={value === ''} {describedby} />
		{/snippet}
		<Calendar {label} max={toDayInput(now)} bind:value />
	</DayWindow>
</div>
