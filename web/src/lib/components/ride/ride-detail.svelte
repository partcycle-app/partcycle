<!--
  One ride: numbers, its bike, what it did to the parts, delete. The ride page
  shows it below its title, the wide rides page in the pane (`panel`).
-->
<script lang="ts">
	import { BicycleIcon, TrashIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import Select from '#lib/components/ui/select.svelte';
	import { formatDuration, formatRideDistance, type UnitSystem } from '#lib/format.js';
	import { hiddenRides, hide, settle, unhide } from '#lib/hidden.svelte.js';
	import type { RideView } from '#lib/ride-page.js';
	import { formatElevation, sourceLabel } from '#lib/rides.js';
	import { showToast } from '#lib/toast.svelte.js';
	import { undoAction } from '#lib/undo.js';
	import { cn } from '#lib/utils.js';
	import RideEffects from './ride-effects.svelte';

	type Schemas = components['schemas'];

	let {
		view,
		bikes,
		units,
		panel = false,
		onchanged,
		onremoved
	}: {
		view: RideView;
		bikes: Schemas['Bike'][];
		units: UnitSystem;
		/** Beside the table: denser, headings one level down. */
		panel?: boolean;
		/** Loads again what shows the ride, which is on another bike now. */
		onchanged: (ride: Schemas['Activity']) => Promise<void>;
		/** The ride is hidden; its delete waits behind the toast. */
		onremoved: (ride: Schemas['Activity']) => Promise<void>;
	} = $props();

	const id = $props.id();
	const ride = $derived(view.ride);
	const choices = $derived(
		bikes.filter(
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

	// The pane may show another ride by the time of an Undo, so it gets the id.
	const patchBike = (rideId: string, bikeId: string | null) =>
		api.PATCH('/v1/activities/{id}', {
			params: { path: { id: rideId } },
			body: { bike_id: bikeId }
		});

	async function moveTo(rideId: string, bikeId: string | null): Promise<boolean> {
		saving = true;
		error = null;
		try {
			const result = await patchBike(rideId, bikeId);
			if (result.data === undefined) {
				const problem = problemOf(result);
				error = problem.detail ?? problem.title;
				return false;
			}
			await onchanged(result.data);
			return true;
		} catch {
			error = offline.detail ?? offline.title;
			return false;
		} finally {
			saving = false;
		}
	}

	async function change(select: HTMLSelectElement): Promise<void> {
		const rideId = ride.id;
		const before = ride.bike_id ?? null;
		const target = select.value === '' ? null : select.value;
		if (!(await moveTo(rideId, target))) {
			// Not saved: show the bike it still has.
			select.value = before ?? '';
			return;
		}
		const name = bikes.find((b) => b.id === target)?.name;
		showToast(
			name === undefined ? 'Ride has no bike now' : `Moved to ${name}`,
			undoAction(() => patchBike(rideId, before))
		);
	}

	/** Deleting waits behind the Undo toast: the API cannot bring a ride back. */
	async function remove(): Promise<void> {
		const gone = ride;
		const rideId = gone.id;
		hide(hiddenRides, rideId);
		showToast(
			`Deleted ${ride.name ?? 'ride'}`,
			{
				label: 'Undo',
				run: () => {
					unhide(hiddenRides, rideId);
				}
			},
			() =>
				settle(
					hiddenRides,
					rideId,
					() =>
						api.DELETE('/v1/activities/{id}', {
							params: { path: { id: rideId } },
							keepalive: true
						}),
					'The ride could not be deleted. It is back in the list.'
				)
		);
		await onremoved(gone);
	}
</script>

<dl
	class={cn(
		'grid grid-cols-2 gap-segment overflow-hidden rounded-xl',
		!panel && 'sm:auto-cols-fr sm:grid-flow-col sm:grid-cols-none'
	)}
>
	{#each numbers as number (number.label)}
		<div
			class={cn(
				'flex flex-col-reverse rounded-xs bg-card px-4 last:odd:col-span-2',
				panel ? 'py-2.5' : 'py-3.5 sm:last:odd:col-span-1'
			)}
		>
			<dt class="text-small text-muted-foreground">{number.label}</dt>
			<dd class={cn('font-semibold', panel ? 'text-lead' : 'text-title')}>{number.value}</dd>
		</div>
	{/each}
</dl>

<section aria-label="Bike">
	<div class="segments">
		<div class="flex items-center gap-3.5 px-4 py-2">
			<BicycleIcon size={24} aria-hidden="true" class="flex-none" />
			<label for={`${id}-bike`} class="flex-none font-medium">Ridden on</label>
			<Select
				id={`${id}-bike`}
				class="ml-auto min-w-0 flex-1 sm:max-w-64"
				value={ride.bike_id ?? ''}
				disabled={saving}
				onchange={(e: Event & { currentTarget: HTMLSelectElement }) => void change(e.currentTarget)}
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

{#if view.effects === null}
	<FormError message="Couldn't load what the ride did to the parts. Reload to try again." />
{:else if (ride.bike_id ?? null) !== null}
	<!-- Another ride or bike starts with everything folded. -->
	{#key `${ride.id} ${ride.bike_id ?? ''}`}
		<RideEffects {ride} effects={view.effects} {units} {panel} />
	{/key}
{/if}

<p class="px-4 text-small text-muted-foreground">
	{ride.source === 'manual' ? '' : 'From '}{sourceLabel(ride.source, ride.origin)}{ride.device_name
		? `, ${ride.device_name}`
		: ''}
</p>

<Button variant="tonal" onclick={() => void remove()} class={panel ? 'mt-auto' : 'mt-2 w-fit'}>
	<TrashIcon aria-hidden="true" /> Delete ride
</Button>
