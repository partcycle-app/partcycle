<!-- Where the part that comes off goes, if there is one, and when it happened. -->
<script lang="ts">
	import type { MountPlace } from '#lib/parts/mounting.js';
	import Segmented from '#lib/components/ui/segmented.svelte';
	import WhenField from '#lib/components/day/when-field.svelte';

	let {
		place,
		goesTo = $bindable(),
		when = $bindable()
	}: {
		place: MountPlace;
		goesTo: 'stock' | 'retired';
		/** `null` = now; otherwise a `datetime-local` value. */
		when: string | null;
	} = $props();
</script>

{#if place.current !== null}
	{const label = $derived(`${place.current.name} goes to`)}
	<div class="flex flex-col gap-2">
		<p class="px-4 text-small font-medium wrap-anywhere text-muted-foreground">{label}</p>
		<Segmented
			{label}
			options={[
				{ value: 'stock', label: 'Stock' },
				{ value: 'retired', label: 'Retired' }
			]}
			bind:value={goesTo}
		/>
	</div>
{/if}
<div class="segments"><WhenField bind:value={when} /></div>
