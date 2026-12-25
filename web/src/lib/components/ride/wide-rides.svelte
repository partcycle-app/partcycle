<!--
  Rides on a wide screen: a table by week and month and the pane with one
  ride. Nothing navigates away.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { UploadSimpleIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import { ComingSoonSearch } from '#lib/components/coming-soon/index.js';
	import { SyncButton } from '#lib/components/intervals/index.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import Segmented from '#lib/components/sheet/segmented.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { UnitSystem } from '#lib/format.js';
	import RidesWithPane from './rides-with-pane.svelte';
	import SameRide from './same-ride.svelte';

	type Schemas = components['schemas'];

	let {
		rides,
		conflicts,
		bikes,
		bikeOptions,
		filter = $bindable(),
		more,
		loading,
		failure,
		units,
		intervals,
		source,
		onchanged
	}: {
		/** Loaded so far, newest first. */
		rides: Schemas['Activity'][];
		conflicts: Schemas['ActivityConflict'][];
		bikes: Schemas['Bike'][];
		bikeOptions: { value: string; label: string }[];
		/** One of `bikeOptions`. */
		filter: string;
		/** Loads the next page; `null` after the last one. */
		more: (() => void) | null;
		loading: boolean;
		failure: string | null;
		units: UnitSystem;
		intervals: Schemas['Integration'] | null;
		/** The loaded page data; the pane loads again once it changes. */
		source: object;
		onchanged: (ride: Schemas['Activity']) => Promise<void>;
	} = $props();

	const names = $derived(new Map(bikes.map((bike) => [bike.id, bike.name])));

	function bikeName(id: string | null | undefined): string | null {
		return id === null || id === undefined ? null : (names.get(id) ?? null);
	}
</script>

<main
	class="flex flex-col gap-5 px-7 pt-5 pb-6 has-data-pane:pr-93 2xl:has-data-pane:pr-105 desktop:text-small"
>
	<header class="flex min-h-12 items-center gap-5">
		<h1 class="text-heading leading-tight font-semibold tracking-tight">Rides</h1>
		<div class="ml-auto w-64"><ComingSoonSearch label="Search rides" /></div>
		<SyncButton integration={intervals} />
		<Button href={resolve('/(app)/rides/import')} variant="tonal">
			<UploadSimpleIcon aria-hidden="true" />Import
		</Button>
	</header>

	{#each conflicts as conflict (conflict.id)}
		<SameRide {conflict} bikeName={bikeName(conflict.existing[0]?.bike_id)} {units} wide />
	{/each}

	<div class="flex flex-col gap-2">
		{#if bikes.length > 0}
			<div class="overflow-x-auto rounded-full">
				<div class="w-max">
					<Segmented label="Bike" options={bikeOptions} bind:value={filter} />
				</div>
			</div>
		{/if}
		{#if rides.length > 0}
			<RidesWithPane
				{rides}
				{bikeName}
				{bikes}
				{units}
				{source}
				href={resolve('/(app)/rides')}
				{onchanged}
			/>
		{:else if !loading && failure === null}
			<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">No rides here.</p>
		{/if}
	</div>
	{#if more !== null}
		<Button variant="tonal" onclick={more} {loading} class="self-start">Load more</Button>
	{/if}
	{#if failure !== null}
		<FormError message={failure} />
	{/if}
</main>
