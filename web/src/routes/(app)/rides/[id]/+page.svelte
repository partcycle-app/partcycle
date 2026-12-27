<script lang="ts">
	import { goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import RideDetail from '#lib/components/rides/ride-detail.svelte';
	import { rideWhen } from '#lib/rides/rides.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const ride = $derived(data.ride);
</script>

<svelte:head>
	<title>{ride.name ?? 'Ride'}</title>
</svelte:head>

<main class="mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7 pb-6">
	<PageHeader
		title={ride.name ?? 'Ride'}
		back={{ href: resolve('/(app)/rides'), label: 'Rides' }}
		note={rideWhen(ride)}
	/>
	<RideDetail
		view={data}
		bikes={data.bikes}
		units={data.user.unit_system}
		onchanged={() => refreshAll()}
		onremoved={() => goto(resolve('/(app)/rides'), { replace: true })}
	/>
</main>
