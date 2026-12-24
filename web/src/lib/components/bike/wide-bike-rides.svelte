<!--
  Rides of a bike on a wide screen: drawing and figures as on the parts tab,
  then the same table and pane as on the rides page.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import type { components } from '#lib/api/schema.js';
	import type { BikeOverview } from '#lib/bike.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import RidesWithPane from '#lib/components/ride/rides-with-pane.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatHours, type UnitSystem } from '#lib/format.js';
	import { rideFigures } from '#lib/rides.js';
	import BikeTop from './bike-top.svelte';

	type Schemas = components['schemas'];

	let {
		bike,
		overview,
		units,
		rides,
		recent,
		bikes,
		more,
		loading,
		failure,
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
		/** Loads the next page; `null` after the last one. */
		more: (() => void) | null;
		loading: boolean;
		failure: string | null;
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

<section aria-label="Rides" class="flex flex-col items-start gap-4 *:w-full">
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
	{#if more !== null}
		<Button variant="tonal" onclick={more} {loading} class="w-auto">Load more</Button>
	{/if}
	{#if failure !== null}
		<FormError message={failure} />
	{/if}
</section>
