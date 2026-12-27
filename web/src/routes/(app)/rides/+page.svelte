<!-- All rides, newest first; above them the ones that were recorded twice. -->
<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { UploadSimpleIcon } from 'phosphor-svelte';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { IntervalsRow, SyncButton } from '#lib/components/imports/index.js';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import ListEnd from '#lib/components/ui/list-end.svelte';
	import RideList from '#lib/components/rides/ride-list.svelte';
	import SameRides from '#lib/components/rides/same-rides.svelte';
	import WideRides from '#lib/components/rides/wide-rides.svelte';
	import Segmented from '#lib/components/ui/segmented.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { hiddenConflicts, hiddenRides } from '#lib/shared/hidden.svelte.js';
	import { PagedList } from '#lib/shared/paged-list.svelte.js';
	import { byPeriod } from '#lib/rides/rides.js';
	import type { PageProps } from './$types';

	type Activity = components['schemas']['Activity'];

	let { data }: PageProps = $props();

	// Wide screens: a table of the rides and a pane with the selected one.
	const wide = new MediaQuery('min-width: 80rem');

	const units = $derived(data.user.unit_system);
	const bikeNames = $derived(new Map(data.bikes.map((b) => [b.id, b.name])));
	const activeBikes = $derived(
		data.bikes.filter((b) => b.retired_at === null || b.retired_at === undefined)
	);

	// "all" bikes, "none" = unassigned, else a bike id. A filter loads its
	// own first page; without one the page's data is used.
	let filter = $state('all');
	const list = new PagedList<Activity>({
		about: () => filter,
		first: () => (filter === 'all' ? { items: data.rides, next: data.next } : null),
		source: () => data.rides,
		get: (query) =>
			api.GET('/v1/activities', {
				params: {
					query: {
						...query,
						bike_id: filter === 'all' || filter === 'none' ? undefined : filter,
						unassigned: filter === 'none' ? true : undefined
					}
				}
			})
	});
	const rides = $derived(list.items.filter((r) => !hiddenRides.ids.includes(r.id)));
	const periods = $derived(byPeriod(rides));
	const bikeOptions = $derived([
		{ value: 'all', label: 'All bikes' },
		...activeBikes.map((bike) => ({ value: bike.id, label: bike.name })),
		{ value: 'none', label: 'No bike' }
	]);
	const conflicts = $derived(data.conflicts.filter((c) => !hiddenConflicts.ids.includes(c.id)));

	/** A ride moved to another bike: the lists are up to date once this is through. */
	async function changed(): Promise<void> {
		await refreshAll();
		await list.settled();
	}

	function bikeName(id: string | null | undefined): string | null {
		return id === null || id === undefined ? null : (bikeNames.get(id) ?? null);
	}
</script>

<svelte:head>
	<title>Rides</title>
</svelte:head>

{#if wide.current && (data.rides.length > 0 || conflicts.length > 0)}
	<WideRides
		{rides}
		{conflicts}
		bikes={data.bikes}
		{bikeOptions}
		bind:filter
		{list}
		{units}
		intervals={data.intervals}
		source={data.rides}
		onchanged={changed}
	/>
{:else}
	<main class="mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7 pb-6">
		<PageHeader title="Rides">
			{#snippet actions()}
				{#if data.rides.length > 0 || conflicts.length > 0}
					<SyncButton integration={data.intervals} icon />
					<Button
						variant="ghost"
						size="icon"
						href={resolve('/(app)/rides/import')}
						aria-label="Import rides"
						class="-mr-2"
					>
						<UploadSimpleIcon aria-hidden="true" class="size-6 desktop:size-5" />
					</Button>
				{/if}
			{/snippet}
		</PageHeader>

		<SameRides {conflicts} {bikeName} {units} />

		{#if data.rides.length > 0 && activeBikes.length > 0}
			<div class="-mx-4 [scrollbar-width:none] overflow-x-auto px-4">
				<div class="w-max min-w-full sm:min-w-0">
					<Segmented label="Bike" options={bikeOptions} bind:value={filter} />
				</div>
			</div>
		{/if}

		{#if rides.length > 0}
			{#each periods as period (period.key)}
				<section aria-labelledby={`rides-${period.key}`}>
					<h2
						id={`rides-${period.key}`}
						class="px-4 pt-1.5 pb-2 text-small font-medium text-muted-foreground"
					>
						{period.label}
					</h2>
					<RideList
						rides={period.rides}
						{units}
						note={(ride: Activity) => bikeName(ride.bike_id) ?? 'No bike'}
						weekdays={period.key === 'week'}
					/>
				</section>
			{/each}
		{:else if filter !== 'all'}
			{#if !list.loading && list.failure === null}
				<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">No rides here.</p>
			{/if}
		{:else if conflicts.length === 0}
			<section class="flex flex-col gap-2 pt-24" aria-labelledby="no-rides">
				<h2 id="no-rides" class="px-1 text-heading font-semibold tracking-tight">No rides yet</h2>
				<p class="max-w-md px-1 text-muted-foreground">
					Bring your whole history with the Strava export, or add single files from a device.
				</p>
				<Button href={resolve('/(app)/rides/import')} size="lg" class="mt-4 sm:self-start">
					<UploadSimpleIcon aria-hidden="true" />Import rides
				</Button>
			</section>
			<section aria-labelledby="automatic" class="pt-3">
				<h2 id="automatic" class="px-4 pb-2 text-small font-medium text-muted-foreground">
					Or let them arrive on their own
				</h2>
				<div class="segments">
					<IntervalsRow
						integration={data.intervals}
						title="Connect Intervals.icu"
						note="Garmin, Wahoo or COROS"
					/>
				</div>
			</section>
		{/if}
		<ListEnd {list} />
	</main>
{/if}
