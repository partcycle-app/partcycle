<script lang="ts">
	import { goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { BicycleIcon, CaretLeftIcon, PencilSimpleIcon, TrashIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatDistance, formatDuration } from '#lib/format.js';
	import { hiddenRides, hide, settle, unhide } from '#lib/hidden.svelte.js';
	import { formatElevation, rideWhen, sourceLabel } from '#lib/rides.js';
	import { showToast } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const ride = $derived(data.ride);
	const units = $derived(data.user.unit_system);
	const bike = $derived(data.bikes.find((b) => b.id === ride.bike_id));
	const choices = $derived(
		data.bikes.filter(
			(b) => b.id === ride.bike_id || b.retired_at === null || b.retired_at === undefined
		)
	);
	const [distanceValue, distanceUnit] = $derived(formatDistance(ride.distance, units).split(' '));

	let changing = $state(false);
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

	async function change(value: string): Promise<void> {
		const before = ride.bike_id ?? null;
		const target = value === '' ? null : value;
		if (target === before) {
			changing = false;
			return;
		}
		if (await moveTo(target)) {
			changing = false;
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

	const sectionTitle =
		'font-mono text-label font-medium tracking-[0.08em] text-muted-foreground uppercase';
	const select =
		'h-11 w-full rounded-lg border border-input bg-surface px-3 text-body outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50';
</script>

<svelte:head>
	<title>{ride.name ?? 'Ride'}</title>
</svelte:head>

<main class="mx-auto flex max-w-3xl flex-col gap-4 px-5 pt-6 pb-6">
	<a
		href={resolve('/(app)/rides')}
		class="-ml-2 flex min-h-11 w-fit items-center gap-1 rounded-lg px-2 text-link hover:bg-accent"
	>
		<CaretLeftIcon size={18} weight="bold" aria-hidden="true" /> Rides
	</a>

	<div>
		<p class={sectionTitle}>{rideWhen(ride)}</p>
		<h1 class="mt-1 text-heading leading-tight font-heading tracking-tight">
			{ride.name ?? 'Ride'}
		</h1>
		<p class="text-small text-muted-foreground">
			From {sourceLabel(ride.source, ride.origin)}{ride.device_name ? ` · ${ride.device_name}` : ''}
		</p>
	</div>

	<dl class="flex flex-wrap items-end gap-x-6 gap-y-2">
		<div>
			<dt class="sr-only">Distance</dt>
			<dd class="font-mono text-figure leading-none font-bold tabular-nums">{distanceValue}</dd>
			<dd class="text-small text-muted-foreground">{distanceUnit}</dd>
		</div>
		<div>
			<dt class="sr-only">Moving time</dt>
			<dd class="font-mono text-title font-bold tabular-nums">
				{formatDuration(ride.moving_time)}
			</dd>
			<dd class="text-small text-muted-foreground">moving</dd>
		</div>
		{#if ride.elevation_gain !== null && ride.elevation_gain !== undefined}
			<div>
				<dt class="sr-only">Elevation</dt>
				<dd class="font-mono text-title font-bold tabular-nums">
					↑{formatElevation(ride.elevation_gain, units)}
				</dd>
				<dd class="font-mono text-small text-muted-foreground tabular-nums">
					{ride.elevation_loss === null || ride.elevation_loss === undefined
						? 'climbed'
						: `↓${formatElevation(ride.elevation_loss, units)}`}
				</dd>
			</div>
		{/if}
	</dl>

	<section class="flex flex-col gap-3 rounded-lg border bg-card p-3" aria-label="Bike">
		<div class="flex items-center gap-3">
			<span
				class="flex size-11 flex-none items-center justify-center rounded-full border text-muted-foreground"
			>
				<BicycleIcon size={22} aria-hidden="true" />
			</span>
			<div class="min-w-0 flex-1">
				<p class="text-small text-muted-foreground">Ridden on</p>
				<p class="truncate text-lead font-bold">{bike?.name ?? 'No bike'}</p>
			</div>
			{#if !changing}
				<Button variant="outline" onclick={() => (changing = true)}>
					<PencilSimpleIcon aria-hidden="true" />
					{bike === undefined ? 'Assign' : 'Change'}
				</Button>
			{/if}
		</div>
		{#if changing}
			<label for="ride-bike" class="sr-only">Bike for this ride</label>
			<select
				id="ride-bike"
				class={select}
				value={ride.bike_id ?? ''}
				disabled={saving}
				onchange={(e) => void change(e.currentTarget.value)}
			>
				{#each choices as option (option.id)}
					<option value={option.id}>{option.name}</option>
				{/each}
				<option value="">No bike</option>
			</select>
		{/if}
	</section>
	<p class="-mt-2 text-small text-muted-foreground">
		Change the bike and the distance moves to its parts.
	</p>
	{#if error !== null}
		<p role="alert" class="text-small text-destructive">{error}</p>
	{/if}

	<Button
		variant="outline"
		onclick={() => void remove()}
		class="w-fit border-destructive text-destructive hover:text-destructive"
	>
		<TrashIcon aria-hidden="true" /> Delete ride
	</Button>
</main>
