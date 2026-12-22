<!--
  All rides, newest first, by month; above them the rides to resolve (an
  import overlapped rides already here: tap the one to keep, Undo in the
  toast).
-->
<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { UploadSimpleIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatDistance, formatShortDate } from '#lib/format.js';
	import { hiddenConflicts, hiddenRides, hide, unhide } from '#lib/hidden.svelte.js';
	import { byMonth, sourceLabel, timeRange } from '#lib/rides.js';
	import { showToast } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	type Activity = components['schemas']['Activity'];
	type ActivityConflict = components['schemas']['ActivityConflict'];

	let { data }: PageProps = $props();

	const units = $derived(data.user.unit_system);
	const bikeNames = $derived(new Map(data.bikes.map((b) => [b.id, b.name])));
	const activeBikes = $derived(
		data.bikes.filter((b) => b.retired_at === null || b.retired_at === undefined)
	);

	// "" = all bikes, "none" = unassigned, else a bike id. A filter loads its
	// own first page; without one the page's data is used.
	let filter = $state('');
	let filtered = $state<{ rides: Activity[]; next: string | null } | null>(null);
	let more = $state<Activity[]>([]);
	let nextCursor = $state<string | null | undefined>(undefined);
	let loading = $state(false);
	let failure = $state<string | null>(null);

	const base = $derived(filtered ?? { rides: data.rides, next: data.next });
	const next = $derived(nextCursor === undefined ? base.next : nextCursor);
	const rides = $derived([...base.rides, ...more].filter((r) => !hiddenRides.ids.includes(r.id)));
	const months = $derived(byMonth(rides));
	const conflicts = $derived(data.conflicts.filter((c) => !hiddenConflicts.ids.includes(c.id)));

	function query(cursor?: string) {
		return {
			limit: 50,
			cursor,
			bike_id: filter === '' || filter === 'none' ? undefined : filter,
			unassigned: filter === 'none' ? true : undefined
		};
	}

	async function fetchPage(
		cursor?: string
	): Promise<{ items: Activity[]; next: string | null } | null> {
		loading = true;
		failure = null;
		try {
			const result = await api.GET('/v1/activities', { params: { query: query(cursor) } });
			if (result.data === undefined) {
				const problem = problemOf(result);
				failure = problem.detail ?? problem.title;
				return null;
			}
			return { items: result.data.items, next: result.data.next_cursor ?? null };
		} catch {
			failure = offline.detail ?? offline.title;
			return null;
		} finally {
			loading = false;
		}
	}

	async function changeFilter(value: string): Promise<void> {
		filter = value;
		more = [];
		nextCursor = undefined;
		if (value === '') {
			filtered = null;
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
		const page = await fetchPage(next);
		if (page !== null) {
			more = [...more, ...page.items];
			nextCursor = page.next;
		}
	}

	/** Keep one side of a conflict; the API call waits for the Undo toast. */
	function keep(conflict: ActivityConflict, incoming: boolean, name: string): void {
		hide(hiddenConflicts, conflict.id);
		const id = conflict.id;
		showToast(
			`Kept ${name}`,
			{
				label: 'Undo',
				run: () => {
					unhide(hiddenConflicts, id);
				}
			},
			async () => {
				try {
					if (incoming) {
						await api.POST('/v1/activity-conflicts/{id}/accept', { params: { path: { id } } });
					} else {
						await api.DELETE('/v1/activity-conflicts/{id}', { params: { path: { id } } });
					}
				} finally {
					unhide(hiddenConflicts, id);
					await refreshAll();
				}
			}
		);
	}

	function bikeLine(ride: Pick<Activity, 'bike_id' | 'source' | 'origin'>): string {
		const bike =
			ride.bike_id === null || ride.bike_id === undefined
				? 'No bike'
				: (bikeNames.get(ride.bike_id) ?? 'Bike');
		return `${bike} · ${sourceLabel(ride.source)}`;
	}

	const sectionTitle =
		'font-mono text-label font-medium tracking-[0.08em] text-muted-foreground uppercase';
	const select =
		'h-11 rounded-lg border border-input bg-surface px-3 text-body font-semibold outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50';
</script>

<svelte:head>
	<title>Rides</title>
</svelte:head>

<main class="mx-auto flex max-w-3xl flex-col gap-4 px-5 pt-11 pb-6">
	<header class="flex items-center justify-between">
		<h1 class="text-heading font-heading tracking-tight">Rides</h1>
		<Button variant="outline" href={resolve('/(app)/rides/import')}>
			<UploadSimpleIcon aria-hidden="true" /> Import
		</Button>
	</header>

	{#if conflicts.length > 0}
		<section
			class="flex flex-col gap-3 rounded-lg border border-dashed border-border-strong bg-card p-3"
			aria-labelledby="to-resolve"
		>
			<h2 id="to-resolve" class={sectionTitle}>To resolve · {conflicts.length}</h2>
			<p class="-mt-1">These rides overlap in time. Tap the one to keep.</p>
			{#each conflicts as conflict (conflict.id)}
				{@const incoming = conflict.incoming}
				<p class="-mb-1 font-mono text-small text-muted-foreground">
					{formatShortDate(new Date(incoming.started_at))}
				</p>
				<div class="grid grid-cols-2 gap-2">
					<button
						type="button"
						onclick={() => {
							keep(conflict, true, incoming.name ?? 'the new ride');
						}}
						class="flex flex-col items-start rounded-lg border bg-background p-2.5 text-left hover:border-brand"
					>
						<span class="w-full truncate font-semibold">{incoming.name ?? 'Ride'}</span>
						<span class="text-small text-muted-foreground">
							{sourceLabel(incoming.source)} · {formatDistance(incoming.distance, units)}
						</span>
						<span class="font-mono text-small text-muted-foreground tabular-nums">
							{timeRange(incoming.started_at, incoming.elapsed_time)}
						</span>
					</button>
					{#each conflict.existing as ride (ride.id)}
						<button
							type="button"
							onclick={() => {
								keep(conflict, false, ride.name ?? 'the ride already here');
							}}
							class="flex flex-col items-start rounded-lg border bg-background p-2.5 text-left hover:border-brand"
						>
							<span class="w-full truncate font-semibold">{ride.name ?? 'Ride'}</span>
							<span class="text-small text-muted-foreground">
								{sourceLabel(ride.source)} · {formatDistance(ride.distance, units)}
							</span>
							<span class="font-mono text-small text-muted-foreground tabular-nums">
								{timeRange(ride.started_at, ride.elapsed_time)}
							</span>
						</button>
					{:else}
						<button
							type="button"
							onclick={() => {
								keep(conflict, true, incoming.name ?? 'the new ride');
							}}
							class="rounded-lg border border-dashed p-2.5 text-small text-muted-foreground hover:border-brand"
						>
							The other ride is gone. Tap to keep this one.
						</button>
					{/each}
				</div>
			{/each}
		</section>
	{/if}

	<div>
		<label for="bike-filter" class="sr-only">Bike</label>
		<select
			id="bike-filter"
			class={select}
			value={filter}
			onchange={(e) => void changeFilter(e.currentTarget.value)}
		>
			<option value="">All bikes</option>
			{#each activeBikes as bike (bike.id)}
				<option value={bike.id}>{bike.name}</option>
			{/each}
			<option value="none">No bike</option>
		</select>
	</div>

	{#if rides.length === 0}
		<div class="rounded-lg border border-dashed p-6 text-center text-muted-foreground">
			{filter === '' ? 'No rides yet. Import your rides to see them here.' : 'No rides here.'}
		</div>
	{:else}
		{#each months as group (group.key)}
			<section class="flex flex-col gap-1" aria-label={group.label}>
				<h2 class={sectionTitle}>{group.label}</h2>
				<ul>
					{#each group.rides as ride (ride.id)}
						<li class="border-b last:border-b-0">
							<a
								href={resolve('/(app)/rides/[id]', { id: ride.id })}
								class="-mx-2 flex min-h-14 items-center gap-3 rounded-lg px-2 py-2 hover:bg-accent"
							>
								<span
									class="w-14 flex-none font-mono text-small text-muted-foreground tabular-nums"
								>
									{formatShortDate(new Date(ride.started_at)).replace(/, \d{4}$/, '')}
								</span>
								<span class="min-w-0 flex-1">
									<span class="block truncate font-semibold">{ride.name ?? 'Ride'}</span>
									<span class="block truncate text-small text-muted-foreground">
										{bikeLine(ride)}
									</span>
								</span>
								<span class="flex-none font-mono font-semibold tabular-nums">
									{formatDistance(ride.distance, units)}
								</span>
							</a>
						</li>
					{/each}
				</ul>
			</section>
		{/each}
		{#if next !== null}
			<Button variant="outline" onclick={() => void loadMore()} disabled={loading}>
				{loading ? 'Loading…' : 'Load more'}
			</Button>
		{/if}
	{/if}
	{#if failure !== null}
		<p role="alert" class="text-small text-destructive">{failure}</p>
	{/if}
</main>
