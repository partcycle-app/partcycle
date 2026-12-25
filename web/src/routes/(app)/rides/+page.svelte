<!-- All rides, newest first; above them the ones that were recorded twice. -->
<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { UploadSimpleIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { IntervalsRow, SyncButton } from '#lib/components/intervals/index.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import PageHeader from '#lib/components/app/page-header.svelte';
	import RideList from '#lib/components/ride/ride-list.svelte';
	import SameRide from '#lib/components/ride/same-ride.svelte';
	import WideRides from '#lib/components/ride/wide-rides.svelte';
	import Segmented from '#lib/components/sheet/segmented.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { hiddenConflicts, hiddenRides } from '#lib/hidden.svelte.js';
	import { byPeriod, withOlder } from '#lib/rides.js';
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
	let filtered = $state<{ rides: Activity[]; next: string | null } | null>(null);
	/** After "Load more": every ride loaded until then, the first page too. */
	let loaded = $state<Activity[]>([]);
	let nextCursor = $state<string | null | undefined>(undefined);
	let loading = $state(false);
	let failure = $state<string | null>(null);
	/** Counts what was asked for; only the answer to the last one counts. */
	let asked = 0;

	const base = $derived(filtered ?? { rides: data.rides, next: data.next });
	const next = $derived(nextCursor === undefined ? base.next : nextCursor);
	const known = $derived(base.next === null ? base.rides : withOlder(base.rides, loaded));
	const rides = $derived(known.filter((r) => !hiddenRides.ids.includes(r.id)));
	const periods = $derived(byPeriod(rides));
	const bikeOptions = $derived([
		{ value: 'all', label: 'All bikes' },
		...activeBikes.map((bike) => ({ value: bike.id, label: bike.name })),
		{ value: 'none', label: 'No bike' }
	]);
	const conflicts = $derived(data.conflicts.filter((c) => !hiddenConflicts.ids.includes(c.id)));

	function query(cursor?: string) {
		return {
			limit: 50,
			cursor,
			bike_id: filter === 'all' || filter === 'none' ? undefined : filter,
			unassigned: filter === 'none' ? true : undefined
		};
	}

	/** `null` if it failed, or if something else was asked for meanwhile. */
	async function fetchPage(
		cursor?: string
	): Promise<{ items: Activity[]; next: string | null } | null> {
		asked += 1;
		const mine = asked;
		loading = true;
		failure = null;
		try {
			const result = await api.GET('/v1/activities', { params: { query: query(cursor) } });
			if (mine !== asked) {
				return null;
			}
			if (result.data === undefined) {
				const problem = problemOf(result);
				failure = problem.detail ?? problem.title;
				return null;
			}
			return { items: result.data.items, next: result.data.next_cursor ?? null };
		} catch {
			if (mine === asked) {
				failure = offline.detail ?? offline.title;
			}
			return null;
		} finally {
			if (mine === asked) {
				loading = false;
			}
		}
	}

	async function changeFilter(value: string): Promise<void> {
		filter = value;
		loaded = [];
		nextCursor = undefined;
		if (value === 'all') {
			filtered = null;
			// No answer is awaited any more.
			asked += 1;
			loading = false;
			failure = null;
			return;
		}
		const page = await fetchPage();
		if (page !== null) {
			filtered = { rides: page.items, next: page.next };
		}
	}

	async function loadMore(): Promise<void> {
		if (next === null) {
			return;
		}
		// The first page may change while this one is on its way.
		const before = known;
		const page = await fetchPage(next);
		if (page !== null) {
			loaded = [...before, ...page.items];
			nextCursor = page.next;
		}
	}

	/** A ride moved to another bike: brings what is loaded up to date. */
	async function changed(ride: Activity): Promise<void> {
		loaded = loaded.map((r) => (r.id === ride.id ? ride : r));
		await Promise.all([refreshAll(), filter === 'all' ? null : changeFilter(filter)]);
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
		bind:filter={() => filter, (value) => void changeFilter(value)}
		more={next === null ? null : () => void loadMore()}
		{loading}
		{failure}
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

		{#each conflicts as conflict (conflict.id)}
			<SameRide {conflict} bikeName={bikeName(conflict.existing[0]?.bike_id)} {units} />
		{/each}

		{#if data.rides.length > 0 && activeBikes.length > 0}
			<div class="-mx-4 [scrollbar-width:none] overflow-x-auto px-4">
				<div class="w-max min-w-full sm:min-w-0">
					<Segmented
						label="Bike"
						options={bikeOptions}
						bind:value={() => filter, (value) => void changeFilter(value)}
					/>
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
			{#if next !== null}
				<Button variant="tonal" onclick={() => void loadMore()} {loading}>Load more</Button>
			{/if}
		{:else if filter !== 'all'}
			{#if !loading && failure === null}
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
		{#if failure !== null}
			<FormError message={failure} />
		{/if}
	</main>
{/if}
