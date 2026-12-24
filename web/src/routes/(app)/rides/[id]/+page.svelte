<script lang="ts">
	import { goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { BicycleIcon, TrashIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import PageHeader from '#lib/components/app/page-header.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import RideEffects from '#lib/components/ride/ride-effects.svelte';
	import Select from '#lib/components/ui/select.svelte';
	import { formatDuration, formatRideDistance } from '#lib/format.js';
	import { hiddenRides, hide, settle, unhide } from '#lib/hidden.svelte.js';
	import { formatElevation, rideWhen, sourceLabel } from '#lib/rides.js';
	import { showToast } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const ride = $derived(data.ride);
	const units = $derived(data.user.unit_system);
	const choices = $derived(
		data.bikes.filter(
			(b) => b.id === ride.bike_id || b.retired_at === null || b.retired_at === undefined
		)
	);
	/** What the ride adds up to, two in a row. */
	const numbers = $derived([
		{ label: 'distance', value: formatRideDistance(ride.distance, units) },
		{ label: 'moving', value: formatDuration(ride.moving_time) },
		...(ride.elevation_gain === null || ride.elevation_gain === undefined
			? []
			: [{ label: 'climbed', value: formatElevation(ride.elevation_gain, units) }]),
		...(ride.elevation_loss === null || ride.elevation_loss === undefined
			? []
			: [{ label: 'descended', value: formatElevation(ride.elevation_loss, units) }])
	]);

	let saving = $state(false);
	let error = $state<string | null>(null);

	async function moveTo(bikeId: string | null): Promise<boolean> {
		saving = true;
		error = null;
		try {
			const result = await api.PATCH('/v1/activities/{id}', {
				params: { path: { id: ride.id } },
				body: { bike_id: bikeId }
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				error = problem.detail ?? problem.title;
				return false;
			}
			await refreshAll();
			return true;
		} catch {
			error = offline.detail ?? offline.title;
			return false;
		} finally {
			saving = false;
		}
	}

	async function change(select: HTMLSelectElement): Promise<void> {
		const before = ride.bike_id ?? null;
		const target = select.value === '' ? null : select.value;
		if (!(await moveTo(target))) {
			// Not saved: show the bike it still has.
			select.value = before ?? '';
		} else {
			const name = data.bikes.find((b) => b.id === target)?.name;
			showToast(name === undefined ? 'Ride has no bike now' : `Moved to ${name}`, {
				label: 'Undo',
				run: async () => {
					await moveTo(before);
				}
			});
		}
	}

	/** Deleting waits behind the Undo toast: the API cannot bring a ride back. */
	async function remove(): Promise<void> {
		const id = ride.id;
		hide(hiddenRides, id);
		showToast(
			`Deleted ${ride.name ?? 'ride'}`,
			{
				label: 'Undo',
				run: () => {
					unhide(hiddenRides, id);
				}
			},
			() =>
				settle(
					hiddenRides,
					id,
					() => api.DELETE('/v1/activities/{id}', { params: { path: { id } }, keepalive: true }),
					'The ride could not be deleted. It is back in the list.'
				)
		);
		await goto(resolve('/(app)/rides'), { replace: true });
	}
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

	<dl
		class="grid grid-cols-2 gap-segment overflow-hidden rounded-xl sm:auto-cols-fr sm:grid-flow-col sm:grid-cols-none"
	>
		{#each numbers as number (number.label)}
			<div
				class="flex flex-col-reverse rounded-xs bg-card px-4 py-3.5 last:odd:col-span-2 sm:last:odd:col-span-1"
			>
				<dt class="text-small text-muted-foreground">{number.label}</dt>
				<dd class="text-title font-semibold">{number.value}</dd>
			</div>
		{/each}
	</dl>

	<section aria-label="Bike">
		<div class="segments">
			<div class="flex items-center gap-3.5 px-4 py-2">
				<BicycleIcon size={24} aria-hidden="true" class="flex-none" />
				<label for="ride-bike" class="flex-none font-medium">Ridden on</label>
				<Select
					id="ride-bike"
					class="ml-auto min-w-0 flex-1 sm:max-w-64"
					value={ride.bike_id ?? ''}
					disabled={saving}
					onchange={(e: Event & { currentTarget: HTMLSelectElement }) =>
						void change(e.currentTarget)}
				>
					{#each choices as option (option.id)}
						<option value={option.id}>{option.name}</option>
					{/each}
					<option value="">No bike</option>
				</Select>
			</div>
		</div>
		{#if (ride.bike_id ?? null) === null}
			<p class="px-4 pt-2 text-small text-muted-foreground">
				Choose a bike and the ride counts for its parts.
			</p>
		{/if}
		{#if error !== null}
			<div class="px-4 pt-2"><FormError message={error} /></div>
		{/if}
	</section>

	{#if data.effects === null}
		<FormError message="Couldn't load what the ride did to the parts. Reload to try again." />
	{:else if (ride.bike_id ?? null) !== null}
		<!-- Another ride or bike starts with everything folded. -->
		{#key `${ride.id} ${ride.bike_id ?? ''}`}
			<RideEffects {ride} effects={data.effects} {units} />
		{/key}
	{/if}

	<p class="px-4 text-small text-muted-foreground">
		{ride.source === 'manual' ? '' : 'From '}{sourceLabel(
			ride.source,
			ride.origin
		)}{ride.device_name ? `, ${ride.device_name}` : ''}
	</p>

	<Button variant="tonal" onclick={() => void remove()} class="mt-2 w-fit">
		<TrashIcon aria-hidden="true" /> Delete ride
	</Button>
</main>
