<script lang="ts">
	import { api, offline, problemOf } from '#lib/api/client.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatDistance, formatDuration, formatShortDate } from '#lib/format.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	// More pages are appended in place; a new load (other bike) starts over.
	let more: typeof data.rides = $derived(data.rides.slice(0, 0));
	let next = $derived(data.next);
	let loading = $state(false);
	let failure = $state<string | null>(null);

	const rides = $derived([...data.rides, ...more]);
	const units = $derived(data.user.unit_system);

	async function loadMore(): Promise<void> {
		if (next === null) {
			return;
		}
		loading = true;
		failure = null;
		try {
			const result = await api.GET('/v1/activities', {
				params: { query: { bike_id: data.bike.id, limit: 50, cursor: next } }
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				failure = problem.detail ?? problem.title;
				return;
			}
			more = [...more, ...result.data.items];
			next = result.data.next_cursor ?? null;
		} catch {
			failure = offline.detail ?? offline.title;
		} finally {
			loading = false;
		}
	}
</script>

<svelte:head>
	<title>{data.bike.name} · Rides</title>
</svelte:head>

{#if rides.length === 0}
	<div class="rounded-lg border border-dashed p-6 text-center text-muted-foreground">
		No rides on this bike yet.
	</div>
{:else}
	<ul class="rounded-lg border bg-card">
		{#each rides as ride (ride.id)}
			<li class="flex items-center gap-3 border-b p-3 last:border-b-0">
				<div class="min-w-0 flex-1">
					<p class="truncate font-semibold">{ride.name ?? 'Ride'}</p>
					<p class="font-mono text-small text-muted-foreground tabular-nums">
						{formatShortDate(new Date(ride.started_at))}
					</p>
				</div>
				<div class="flex-none text-right font-mono tabular-nums">
					<p class="font-semibold">{formatDistance(ride.distance, units)}</p>
					<p class="text-small text-muted-foreground">{formatDuration(ride.moving_time)}</p>
				</div>
			</li>
		{/each}
	</ul>
	{#if next !== null}
		<Button variant="outline" onclick={() => void loadMore()} disabled={loading}>
			{loading ? 'Loading…' : 'Load more'}
		</Button>
	{/if}
	{#if failure !== null}
		<p role="alert" class="text-small text-status-soon">{failure}</p>
	{/if}
{/if}
