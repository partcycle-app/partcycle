<!--
  The garage on a wide screen: the bikes side by side, the parts of all bikes
  by what comes up next, and a pane. It has the last rides until a part is
  chosen.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { CaretRightIcon, PlusIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import type { NextRow } from '#lib/bikes/bike.js';
	import SidePane from '#lib/components/ui/side-pane.svelte';
	import BikeDrawing from '#lib/components/parts/drawing/bike-drawing.svelte';
	import PartSearch from '#lib/components/parts/part-search.svelte';
	import PartsWithPane from '#lib/components/parts/parts-with-pane.svelte';
	import RetiredBikes from './retired-bikes.svelte';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import RideList from '#lib/components/rides/ride-list.svelte';
	import SameRide from '#lib/components/rides/same-ride.svelte';
	import Segmented from '#lib/components/ui/segmented.svelte';
	import { StatusChip } from '#lib/components/status/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatDistance, type UnitSystem } from '#lib/shared/format.js';
	import type { Garage } from '#lib/bikes/garage.js';
	import { hiddenConflicts, hiddenRides } from '#lib/shared/hidden.svelte.js';

	type Schemas = components['schemas'];

	let {
		garage,
		nextUp,
		retired,
		distance,
		rides,
		conflicts,
		units
	}: {
		garage: Garage;
		nextUp: NextRow[];
		retired: Schemas['Bike'][];
		/** Metres on all bikes. */
		distance: number;
		/** The latest ones. */
		rides: Schemas['Activity'][];
		/** The first of them, and how many there are in all. */
		conflicts: { items: Schemas['ActivityConflict'][]; count: number };
		units: UnitSystem;
	} = $props();

	const bikes = $derived(garage.bikes);
	const names = $derived(new Map(bikes.map((bike) => [bike.id, bike.name])));

	let query = $state('');
	/** A bike's id, or all of them. A bike that is gone counts as all. */
	let chosen = $state('all');
	const filter = $derived(names.has(chosen) ? chosen : 'all');
	const rows = $derived(filter === 'all' ? nextUp : nextUp.filter((row) => row.bikeId === filter));

	const requested = $derived(page.state.part ?? page.url.searchParams.get('part'));
	const selected = $derived(nextUp.find((row) => row.id === requested && !row.isBike)?.id ?? null);

	const toResolve = $derived(
		conflicts.items.filter((conflict) => !hiddenConflicts.ids.includes(conflict.id))
	);
	/** Without the ones that wait behind an Undo toast. */
	const toResolveCount = $derived(conflicts.count - (conflicts.items.length - toResolve.length));
	const lastRides = $derived(rides.filter((ride) => !hiddenRides.ids.includes(ride.id)));
	const needed = $derived(nextUp.filter((row) => row.spares !== null).slice(0, 4));

	function bikeName(id: string | null | undefined): string | null {
		return id === null || id === undefined
			? null
			: (names.get(id) ?? retired.find((bike) => bike.id === id)?.name ?? null);
	}

	const label = 'px-4 pb-2 text-small font-medium text-muted-foreground';
	const line = 'flex min-h-row-dense items-center gap-3.5 px-4 py-2';
</script>

<main
	class="flex flex-col gap-5 px-7 pt-5 pb-6 has-data-pane:pr-93 2xl:has-data-pane:pr-105 desktop:text-small"
>
	<header class="flex min-h-12 items-center gap-5">
		<h1 class="text-heading leading-tight font-semibold tracking-tight">Garage</h1>
		<p class="text-muted-foreground">
			{bikes.length}
			{bikes.length === 1 ? 'bike' : 'bikes'}, {formatDistance(distance, units)}
		</p>
		<div class="ml-auto w-60"><PartSearch bind:value={query} /></div>
		<Button href={resolve('/(app)/bikes/new')} variant="tonal">
			<PlusIcon aria-hidden="true" />Add bike
		</Button>
	</header>

	<section aria-label="Bikes">
		<ul
			class="grid grid-cols-[repeat(auto-fit,minmax(13rem,1fr))] gap-segment overflow-hidden rounded-xl"
		>
			{#each bikes as bike (bike.id)}
				<li class="flex rounded-xs bg-card">
					<a
						href={resolve('/(app)/bikes/[id]', { id: bike.id })}
						class="flex min-w-0 flex-1 flex-col gap-3 rounded-xs px-5 pt-4 pb-5 -outline-offset-2 hover:bg-raised"
					>
						<div class="flex items-start justify-between gap-3">
							<div class="min-w-0">
								<p class="line-clamp-2 text-lead leading-snug font-semibold wrap-anywhere">
									{bike.name}
								</p>
								<p class="text-muted-foreground">{bike.distance}</p>
							</div>
							{#if bike.status !== 'ok'}
								<StatusChip
									status={bike.status}
									label={bike.status === 'due'
										? `${String(bike.due)} due`
										: `${String(bike.soon)} soon`}
								/>
							{:else if bike.tracked}
								<span class="flex-none text-muted-foreground">All good</span>
							{/if}
						</div>
						<div class="mx-auto w-full max-w-64">
							<BikeDrawing drawing={bike.type ?? 'gravel'} parts={bike.drawn} />
						</div>
					</a>
				</li>
			{/each}
		</ul>
	</section>

	<section aria-labelledby="next-up" class="flex flex-col gap-2">
		<div class="flex min-h-touch items-center justify-between gap-5 desktop:min-h-dense">
			<h2 id="next-up" class="px-2.5 text-lead font-semibold">Next up</h2>
			{#if bikes.length > 1 && nextUp.length > 0}
				<div class="overflow-x-auto rounded-full">
					<Segmented
						label="Bike"
						options={[
							{ value: 'all', label: 'All bikes' },
							...bikes.map((bike) => ({ value: bike.id, label: bike.name }))
						]}
						bind:value={() => filter, (value) => (chosen = value)}
					/>
				</div>
			{/if}
		</div>
		{#if rows.length === 0}
			<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">
				No services planned{filter === 'all' ? ' yet' : ` for ${bikeName(filter) ?? ''}`}.
			</p>
		{/if}
		<PartsWithPane
			groups={rows.length === 0 ? [] : [{ key: 'next', label: null, rows }]}
			columns={['name', 'bike', 'next', 'left', 'last']}
			{query}
			{units}
			source={garage}
			href={resolve('/(app)')}
			{selected}
			{idle}
		/>
	</section>

	<RetiredBikes bikes={retired} {units} />
</main>

{#snippet idle()}
	<SidePane aria-label="Rides and stock" class="gap-6 p-6">
		{#if toResolve[0] !== undefined}
			{const conflict = $derived(toResolve[0])}
			<div class="flex flex-col gap-1">
				<SameRide {conflict} bikeName={bikeName(conflict.existing[0]?.bike_id)} {units} />
				{#if toResolveCount > 1}
					<a
						href={resolve('/(app)/rides')}
						class="flex min-h-dense items-center gap-1 self-start px-4 font-medium hover:underline"
					>
						{toResolveCount - 1} more to resolve
						<CaretRightIcon size={14} weight="bold" aria-hidden="true" />
					</a>
				{/if}
			</div>
		{/if}

		<section aria-labelledby="last-rides">
			<h2 id="last-rides" class={label}>Last rides</h2>
			{#if lastRides.length === 0}
				<div class="flex flex-col items-start gap-3 rounded-xl bg-card px-4 py-4">
					<p class="text-muted-foreground">No rides yet.</p>
					<Button href={resolve('/(app)/rides/import')} variant="tonal">Import rides</Button>
				</div>
			{:else}
				<RideList
					rides={lastRides}
					{units}
					note={(ride: Schemas['Activity']) => bikeName(ride.bike_id) ?? 'No bike'}
				/>
			{/if}
		</section>

		{#if needed.length > 0}
			<section aria-labelledby="stock">
				<h2 id="stock" class={label}>In stock for what is next</h2>
				<ul class="segments">
					{#each needed as row (row.id)}
						<li class={[line, 'min-h-row-dense!']}>
							<PartIcon type={row.type} />
							<span class="min-w-0 flex-1">
								<span class="block truncate font-medium">{row.name}</span>
								<span class="block truncate text-muted-foreground">{row.value}</span>
							</span>
							<span class="flex-none font-semibold">
								{row.spares === 0 ? 'None' : `${String(row.spares)} spare`}
							</span>
						</li>
					{/each}
				</ul>
			</section>
		{/if}
	</SidePane>
{/snippet}
