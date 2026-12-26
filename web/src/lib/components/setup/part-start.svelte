<!-- When a part in the setup of a bike was mounted, and what it had ridden before. -->
<script lang="ts">
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { toDayInput } from '#lib/day.js';
	import type { UnitSystem } from '#lib/format.js';
	import { startProblem, type SetupPart } from '#lib/setup.js';

	/** `part` is the page's own state: typing changes it. */
	let {
		part = $bindable(),
		hintId,
		units
	}: { part: SetupPart; hintId: string; units: UnitSystem } = $props();

	const now = new Date();
	const today = toDayInput(now);
	const unit = $derived(units === 'imperial' ? 'mi' : 'km');
	const wrong = $derived(startProblem(part, units, now));

	const field =
		'flex min-h-touch items-center gap-4 rounded-md bg-raised px-4 -outline-offset-2 outline-ring focus-within:outline-2';
	const input =
		'min-w-0 flex-1 self-stretch bg-transparent text-right font-semibold outline-none placeholder:font-normal placeholder:text-muted-foreground';
</script>

<label class={field}>
	<span class="font-medium">Mounted on</span>
	<input
		type="date"
		max={today}
		bind:value={part.mountedOn}
		aria-invalid={wrong?.field === 'day' ? true : undefined}
		aria-describedby={hintId}
		class="ml-auto self-stretch bg-transparent font-semibold outline-none"
	/>
</label>
<label class={field}>
	<span class="font-medium">Ridden before</span>
	<input
		inputmode="numeric"
		autocomplete="off"
		placeholder="Optional"
		bind:value={part.riddenBefore}
		aria-invalid={wrong?.field === 'ridden' ? true : undefined}
		aria-describedby={hintId}
		class={input}
	/>
	<span class="-ml-2 text-muted-foreground">{unit}</span>
</label>
{#if wrong !== null}
	<FormError id={hintId} message={wrong.message} />
{:else}
	<p id={hintId} class="text-small text-muted-foreground">
		Rides from that day on count. Add what it had ridden before, e.g. on another bike.
	</p>
{/if}
{#if part.mountedOn !== '' || part.riddenBefore !== ''}
	<Button
		variant="ghost"
		class="-ml-3 self-start px-3"
		onclick={() => {
			part.mountedOn = '';
			part.riddenBefore = '';
		}}
	>
		Reset
	</Button>
{/if}
