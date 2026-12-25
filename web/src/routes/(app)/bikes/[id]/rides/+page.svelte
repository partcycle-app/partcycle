<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { refreshAll } from '$app/navigation';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import WideBikeRides from '#lib/components/bike/wide-bike-rides.svelte';
	import RideList from '#lib/components/ride/ride-list.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatDuration } from '#lib/format.js';
	import { hiddenRides } from '#lib/hidden.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	// More pages are appended in place; a new load (other bike) starts over.
	let more: typeof data.rides = $derived(data.rides.slice(0, 0));
	let next = $derived(data.next);
	let loading = $state(false);
	let failure = $state<string | null>(null);

	// Wide screens: a table of the rides and a pane with the selected one.
	const wide = new MediaQuery('min-width: 80rem');

	const rides = $derived([...data.rides, ...more].filter((r) => !hiddenRides.ids.includes(r.id)));
	const units = $derived(data.user.unit_system);

	async function loadMore(): Promise<void> {
		if (next === null) {
			return;
		}
		const bikeId = data.bike.id;
		loading = true;
		failure = null;
		try {
			const result = await api.GET('/v1/activities', {
				params: { query: { bike_id: bikeId, limit: 50, cursor: next } }
			});
			// The rider went on to another bike meanwhile.
			if (data.bike.id !== bikeId) {
				return;
			}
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

{#if wide.current}
	<!-- Another bike starts over: its own selection. -->
	{#key data.bike.id}
		<WideBikeRides
			bike={data.bike}
			overview={data.overview}
			{units}
			{rides}
			recent={data.recent.filter((r) => !hiddenRides.ids.includes(r.id))}
			bikes={data.bikes}
			more={next === null ? null : () => void loadMore()}
			{loading}
			{failure}
			source={data.rides}
			onchanged={() => refreshAll()}
		/>
	{/key}
{:else if rides.length === 0}
	<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">No rides on this bike yet.</p>
{:else}
	<RideList
		{rides}
		{units}
		note={(ride: (typeof rides)[number]) => formatDuration(ride.moving_time)}
	/>
	{#if next !== null}
		<Button variant="tonal" onclick={() => void loadMore()} {loading}>Load more</Button>
	{/if}
	{#if failure !== null}
		<FormError message={failure} />
	{/if}
{/if}
