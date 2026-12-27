<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { api } from '#lib/api/client.js';
	import ListEnd from '#lib/components/ui/list-end.svelte';
	import { wideBikeRides } from '#lib/components/rides/lazy.js';
	import RideList from '#lib/components/rides/ride-list.svelte';
	import { formatDuration } from '#lib/shared/format.js';
	import { hiddenRides } from '#lib/shared/hidden.svelte.js';
	import { PagedList } from '#lib/shared/paged-list.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	wideBikeRides.follow();
	const WideBikeRides = $derived(wideBikeRides.current);

	const list = new PagedList<(typeof data.rides)[number]>({
		about: () => data.bike.id,
		first: () => ({ items: data.rides, next: data.next }),
		source: () => data.rides,
		get: (query) =>
			api.GET('/v1/activities', { params: { query: { ...query, bike_id: data.bike.id } } })
	});

	const rides = $derived(list.items.filter((r) => !hiddenRides.ids.includes(r.id)));
	const units = $derived(data.user.unit_system);

	async function changed(): Promise<void> {
		await refreshAll();
		await list.settled();
	}
</script>

<svelte:head>
	<title>{data.bike.name} · Rides</title>
</svelte:head>

{#if WideBikeRides !== null}
	<!-- Another bike starts over: its own selection. -->
	{#key data.bike.id}
		<WideBikeRides
			bike={data.bike}
			overview={data.overview}
			{units}
			{rides}
			recent={data.recent.filter((r) => !hiddenRides.ids.includes(r.id))}
			bikes={data.bikes}
			{list}
			source={data.rides}
			onchanged={changed}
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
	<ListEnd {list} />
{/if}
