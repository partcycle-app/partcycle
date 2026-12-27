<!--
  Rides of a bike on a wide screen: drawing and figures as on the parts tab,
  then the same table and pane as on the rides page.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import type { components } from '#lib/api/schema.js';
	import type { BikeOverview } from '#lib/bikes/bike.js';
	import ListEnd from '#lib/components/ui/list-end.svelte';
	import RidesWithPane from './rides-with-pane.svelte';
	import { formatHours, type UnitSystem } from '#lib/shared/format.js';
	import type { PagedList } from '#lib/shared/paged-list.svelte.js';
	import { rideFigures } from '#lib/rides/rides.js';
	import BikeTop from '#lib/components/bikes/bike-top.svelte';

	type Schemas = components['schemas'];

	let {
		bike,
		overview,
		units,
		rides,
		recent,
		bikes,
		list,
		source,
		onchanged
	}: {
		bike: Pick<Schemas['BikeDetail'], 'id' | 'bike_type' | 'usage'>;
		overview: BikeOverview;
		units: UnitSystem;
		/** Loaded so far, newest first. */
		rides: Schemas['Activity'][];
		/** All rides of this month and the last. */
		recent: Schemas['Activity'][];
		bikes: Schemas['Bike'][];
		/** Where the rides come from. */
		list: PagedList<Schemas['Activity']>;
		/** The loaded page data; the pane loads again once it changes. */
		source: object;
		onchanged: (ride: Schemas['Activity']) => Promise<void>;
	} = $props();

	const figures = $derived([
		...rideFigures(rides[0], recent, units, new Date()),
		{ label: 'In total', value: `${formatHours(bike.usage.moving_time)} moving` }
	]);
</script>

<BikeTop type={bike.bike_type} parts={overview.drawn} {figures} />

<section aria-label="Rides" class="flex flex-col gap-4">
	{#if rides.length === 0}
		<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">No rides on this bike yet.</p>
	{:else}
		<RidesWithPane
			{rides}
			{bikes}
			{units}
			{source}
			href={resolve('/(app)/bikes/[id]/rides', { id: bike.id })}
			{onchanged}
		/>
	{/if}
	<ListEnd {list} class="self-start" />
</section>
