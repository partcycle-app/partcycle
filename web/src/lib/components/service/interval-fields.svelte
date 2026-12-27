<!--
	The fields for an interval of the user's own, with round values to pick
	from. A kind that counts in two units has a field for each.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import type { components } from '#lib/api/schema.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { amountText, kindUnits, shortcuts, type OwnTexts } from '#lib/service/rule-card.js';
	import { customUnit } from '#lib/service/service.js';
	import Chips from '#lib/components/ui/chips.svelte';

	type Interval = components['schemas']['Interval'];

	let {
		kind,
		units,
		texts = $bindable()
	}: {
		/** Fixed: another kind needs new fields (`{#key}`). */
		kind: components['schemas']['ServiceKind'];
		units: UnitSystem;
		/** What the fields say; read it with `readOwn`. */
		texts: OwnTexts;
	} = $props();

	const id = $props.id();
	const fields = untrack(() =>
		kindUnits(kind).map((unit) => ({ unit, options: shortcuts(texts[unit] ?? '', unit, kind) }))
	);
	const names: Record<Interval, string> = {
		distance: 'Distance',
		moving_time: 'Ride time',
		days: 'Time'
	};
</script>

{#each fields as { unit, options } (unit)}
	<div class="flex flex-col gap-2">
		<label for={`${id}-${unit}`} class="px-4 text-small font-medium text-muted-foreground">
			{names[unit]}, in {customUnit(unit, units)}
		</label>
		<Input
			id={`${id}-${unit}`}
			inputmode="decimal"
			autocomplete="off"
			bind:value={texts[unit]}
			placeholder={fields.length > 1 ? 'None' : '0'}
			class="text-center text-figure font-semibold"
		/>
		<Chips
			label={`${names[unit]}, shortcuts`}
			options={options.map((text) => ({
				value: text,
				label: unit === 'days' ? amountText(Number(text), unit, units) : text
			}))}
			bind:value={() => texts[unit] ?? '', (text) => (texts[unit] = text)}
		/>
	</div>
{/each}
