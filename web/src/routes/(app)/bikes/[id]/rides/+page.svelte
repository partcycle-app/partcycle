<script lang="ts">
	import { resolve } from '$app/paths';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import FormError from '#lib/components/app/form-error.svelte';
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
	<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">No rides on this bike yet.</p>
{:else}
	<ul class="segments">
		{#each rides as ride (ride.id)}
			<li class="flex overflow-hidden desktop:min-h-row-dense">
				<a
					href={resolve('/(app)/rides/[id]', { id: ride.id })}
					class="flex min-w-0 flex-1 items-center gap-3.5 px-4 py-2.5 -outline-offset-2 hover:bg-raised"
				>
					<span class="min-w-0 flex-1">
						<span class="line-clamp-2 leading-snug font-medium wrap-anywhere">
							{ride.name ?? 'Ride'}
						</span>
						<span class="block text-small text-muted-foreground">
							{formatDuration(ride.moving_time)}
						</span>
					</span>
					<span class="flex-none text-right">
						<span class="block font-semibold">{formatDistance(ride.distance, units)}</span>
						<span class="block text-small text-muted-foreground">
							{formatShortDate(new Date(ride.started_at))}
						</span>
					</span>
				</a>
			</li>
		{/each}
	</ul>
	{#if next !== null}
		<Button variant="tonal" onclick={() => void loadMore()} {loading}>Load more</Button>
	{/if}
	{#if failure !== null}
		<FormError message={failure} />
	{/if}
{/if}
