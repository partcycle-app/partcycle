<!-- Since when a part in the setup of a bike counts: with the bike, or a day of its own. -->
<script lang="ts">
	import FormError from '#lib/components/ui/form-error.svelte';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import Segmented from '#lib/components/ui/segmented.svelte';
	import Calendar from '#lib/components/ui/calendar.svelte';
	import { startOfDay, toDayInput } from '#lib/shared/day.js';
	import { formatShortDate, type UnitSystem } from '#lib/shared/format.js';
	import {
		mountedDay,
		startNote,
		startProblem,
		type SetupPart,
		type UsualStart
	} from '#lib/bikes/setup.js';
	import DayButton from './day-button.svelte';

	/** `part` is the page's own state: typing changes it. */
	let {
		part = $bindable(),
		parts,
		usual,
		units,
		class: className
	}: {
		part: SetupPart;
		/** All parts, for the day of the one it hangs on. */
		parts: SetupPart[];
		usual: UsualStart;
		units: UnitSystem;
		class?: string;
	} = $props();

	const hintId = $props.id();
	const now = new Date();
	const wrong = $derived(startProblem(part, units, now));
	const day = $derived(mountedDay(part, parts));
	const text = $derived(day === '' ? usual.label : formatShortDate(startOfDay(day), now));

	type Start = 'with' | 'own';
	/** Asked for a day of its own, though none is picked yet. */
	let asked = $state(false);
	/** The day picked before, for a change of mind. */
	let before = '';
	const start = $derived<Start>(asked || part.mountedOn !== '' ? 'own' : 'with');

	function choose(to: Start): void {
		asked = to === 'own';
		if (to === 'own') {
			part.mountedOn ||= before;
		} else {
			before = part.mountedOn;
			part.mountedOn = '';
		}
	}
</script>

<DayButton
	{text}
	set={part.mountedOn !== '' || part.riddenBefore.trim() !== ''}
	wrong={wrong !== null}
	label={`${part.name}, mounted: ${text}. Change`}
	title={part.name}
	subtitle="When was it mounted?"
	class={className}
	onreset={() => {
		asked = false;
		before = '';
		part.mountedOn = '';
		part.riddenBefore = '';
	}}
>
	{#snippet icon()}<PartIcon type={part.type} class="size-7" />{/snippet}
	<Segmented
		label="Mounted"
		options={[
			{ value: 'with', label: part.parent === null ? 'With the bike' : 'With the wheel' },
			{ value: 'own', label: 'Own day' }
		]}
		bind:value={() => start, choose}
	/>
	{#if start === 'own'}
		<Calendar label="Mounted on" max={toDayInput(now)} bind:value={part.mountedOn} />
	{/if}
	<label
		class="flex min-h-touch items-center gap-2 rounded-md bg-raised px-3.5 -outline-offset-2 outline-ring focus-within:outline-2"
	>
		<span class="text-muted-foreground">Ridden before</span>
		<input
			inputmode="numeric"
			autocomplete="off"
			placeholder="Optional"
			bind:value={part.riddenBefore}
			aria-invalid={wrong === null ? undefined : true}
			aria-describedby={hintId}
			class="min-w-0 flex-1 self-stretch bg-transparent text-right font-semibold outline-none placeholder:font-normal placeholder:text-muted-foreground"
		/>
		<span class="text-muted-foreground">{units === 'imperial' ? 'mi' : 'km'}</span>
	</label>
	{#if wrong !== null}
		<FormError id={hintId} message={wrong.message} />
	{:else}
		<p id={hintId} class="px-1 text-small text-muted-foreground">
			{start === 'own' && part.mountedOn === ''
				? 'Pick the day it was mounted.'
				: startNote(part, parts, usual, units, now)}
		</p>
	{/if}
</DayButton>
