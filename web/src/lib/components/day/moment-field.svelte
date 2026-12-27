<!-- A day with its time as a row of a form, our calendar and the time behind it. -->
<script lang="ts">
	import { untrack, type Component } from 'svelte';
	import FormError from '#lib/components/ui/form-error.svelte';
	import Calendar from '#lib/components/ui/calendar.svelte';
	import { formatMoment } from '#lib/shared/day.js';
	import DayRow from './day-row.svelte';
	import DayWindow from './day-window.svelte';

	let {
		value = $bindable(),
		label,
		about,
		none = 'Now',
		start,
		min,
		max,
		problem = null,
		resets = false,
		icon
	}: {
		/** A `datetime-local` value, `null` for none. */
		value: string | null;
		/** What it is, e.g. "Date". */
		label: string;
		/** One line on what is asked. */
		about: string;
		/** Shown without a moment. */
		none?: string;
		/** Where the calendar and the time begin without a moment. */
		start: string;
		/** First and last moment; the calendar offers their days. */
		min?: string;
		max: string;
		/** What is wrong with it. */
		problem?: string | null;
		/** Whether "Reset" goes back to what was there at first. */
		resets?: boolean;
		icon?: Component<{ size?: number; class?: string; 'aria-hidden'?: 'true' }>;
	} = $props();

	const id = $props.id();
	const first = untrack(() => value);
	const now = new Date();
	const shown = $derived(value ?? start);
	const text = $derived(value === null ? none : formatMoment(new Date(value), now));
</script>

<!-- One element, as a row of a segmented list is. -->
<div>
	<DayWindow
		title={label}
		subtitle={about}
		align="end"
		set={value !== first}
		onreset={resets
			? () => {
					value = first;
				}
			: undefined}
	>
		{#snippet trigger(props: Record<string, unknown>, open: boolean)}
			<DayRow
				{...props}
				{label}
				{text}
				{open}
				{icon}
				empty={value === null}
				wrong={problem !== null}
			/>
		{/snippet}
		<Calendar
			{label}
			min={min?.slice(0, 10)}
			max={max.slice(0, 10)}
			bind:value={() => shown.slice(0, 10), (day) => (value = `${day}T${shown.slice(11, 16)}`)}
		/>
		<label
			class="flex min-h-touch items-center gap-2 rounded-md bg-raised px-3.5 -outline-offset-2 outline-ring focus-within:outline-2"
		>
			<span class="flex-1 text-muted-foreground">Time</span>
			<!-- Typed with a keyboard; a phone brings its own clock. No list of the browser's. -->
			<input
				type="time"
				value={shown.slice(11, 16)}
				oninput={(event) => {
					// Empty while a part of it is missing: the last whole time holds.
					if (event.currentTarget.value !== '') {
						value = `${shown.slice(0, 10)}T${event.currentTarget.value}`;
					}
				}}
				aria-invalid={problem === null ? undefined : true}
				aria-describedby={problem === null ? undefined : id}
				class="self-stretch bg-transparent font-semibold outline-none [&::-webkit-calendar-picker-indicator]:hidden"
			/>
		</label>
		{#if problem !== null}
			<FormError {id} message={problem} />
		{/if}
	</DayWindow>
</div>
