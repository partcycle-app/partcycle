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
	import type { NextRow } from '#lib/bike.js';
	import BikeDrawing from '#lib/components/bike/bike-drawing.svelte';
	import PartSearch from '#lib/components/bike/part-search.svelte';
	import PartsWithPane from '#lib/components/bike/parts-with-pane.svelte';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import Segmented from '#lib/components/sheet/segmented.svelte';
	import { StatusChip } from '#lib/components/status/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatDistance, formatShortDate, type UnitSystem } from '#lib/format.js';
	import type { Garage } from '#lib/garage.js';
	import { hiddenConflicts, hiddenRides } from '#lib/hidden.svelte.js';
	import SameRide from './same-ride.svelte';

	type Schemas = components['schemas'];

	let {
		garage,
		nextUp,
		distance,
		rides,
		conflicts,
		units
	}: {
		garage: Garage;
		nextUp: NextRow[];
		/** Metres on all bikes. */
		distance: number;
		/** The latest ones. */
		rides: Schemas['Activity'][];
		conflicts: { items: Schemas['ActivityConflict'][] };
		units: UnitSystem;
	} = $props();

	const now = new Date();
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
	const lastRides = $derived(rides.filter((ride) => !hiddenRides.ids.includes(ride.id)));
	const needed = $derived(nextUp.filter((row) => row.spares !== null).slice(0, 4));

	function bikeName(id: string | null | undefined): string | null {
		return id === null || id === undefined ? null : (names.get(id) ?? null);
	}

	const label = 'px-4 pb-2 font-medium text-muted-foreground';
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
</main>

{#snippet idle()}
	<aside
		data-pane
		aria-label="Rides and stock"
		class="fixed inset-y-0 right-0 flex w-86 flex-col gap-6 overflow-y-auto bg-panel p-6 2xl:w-98"
	>
		{#if toResolve[0] !== undefined}
			{const conflict = $derived(toResolve[0])}
			<div class="flex flex-col gap-1">
				<SameRide {conflict} bikeName={bikeName(conflict.existing[0]?.bike_id)} {units} />
				{#if toResolve.length > 1}
					<a
						href={resolve('/(app)/rides')}
						class="flex min-h-dense items-center gap-1 self-start px-4 font-medium hover:underline"
					>
						{toResolve.length - 1} more to resolve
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
				<ul class="segments">
					{#each lastRides as ride (ride.id)}
						<li class="flex min-h-0! overflow-hidden">
							<a
								href={resolve('/(app)/rides/[id]', { id: ride.id })}
								class={[line, 'min-w-0 flex-1 -outline-offset-2 hover:bg-raised']}
							>
								<span class="min-w-0 flex-1">
									<span class="block truncate font-medium">{ride.name ?? 'Ride'}</span>
									<span class="block truncate text-muted-foreground">
										{bikeName(ride.bike_id) ?? 'No bike'}
									</span>
								</span>
								<span class="flex-none text-right">
									<span class="block font-semibold">{formatDistance(ride.distance, units)}</span>
									<span class="block text-muted-foreground">
										{formatShortDate(new Date(ride.started_at), now)}
									</span>
								</span>
							</a>
						</li>
					{/each}
				</ul>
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
	</aside>
{/snippet}
