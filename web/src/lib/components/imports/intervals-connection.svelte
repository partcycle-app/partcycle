<!-- Connect Intervals.icu, match the bikes, then its state with "Sync now" and the way out. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import {
		ArrowsClockwiseIcon,
		BicycleIcon,
		CalendarBlankIcon,
		CaretRightIcon,
		InfoIcon,
		PlugsConnectedIcon,
		PlugsIcon
	} from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { isRevoked, statusLine } from '#lib/imports/intervals.js';
	import { connectionOf, disconnect, link, syncNow, watchSync } from '#lib/imports/sync.svelte.js';
	import { formatCount, formatShortDate, type UnitSystem } from '#lib/shared/format.js';
	import ConnectForm from './connect-form.svelte';
	import SetupForm from './setup-form.svelte';

	let {
		integration,
		bikes,
		units,
		editing = $bindable()
	}: {
		integration: components['schemas']['Integration'];
		bikes: components['schemas']['Bike'][];
		units: UnitSystem;
		/** Changes where the rides go. */
		editing: boolean;
	} = $props();

	const methods = $derived(integration.methods);
	const connection = $derived(connectionOf(integration));
	const revoked = $derived(connection !== null && isRevoked(connection));

	const names = $derived(new Map(bikes.map((bike) => [bike.id, bike.name])));

	function goesTo(id: string | null | undefined): string {
		return (id === null || id === undefined ? undefined : names.get(id)) ?? 'No bike';
	}

	/** Midnight here, not in UTC, or the day before shows west of Greenwich. */
	const day = (value: string): string => formatShortDate(new Date(`${value}T00:00:00`));

	onMount(() => {
		// The first sync still runs, e.g. after a reload.
		if (connection?.status === 'active' && !revoked && (connection.synced_at ?? null) === null) {
			void watchSync(null);
		}
	});

	async function saved(): Promise<void> {
		const before = connection?.synced_at;
		await refreshAll();
		editing = false;
		void watchSync(before);
	}

	const steps = [
		'At Intervals.icu, connect the service your bike computer or watch uploads to, such as Garmin, Wahoo or COROS.',
		'Connect Intervals.icu here and choose where the rides of each bike go.',
		'New rides arrive on their own from then on.'
	];
	const heading = 'px-4 pb-2 text-small font-medium text-muted-foreground';
	const row = 'flex items-center gap-3.5 px-4 py-2.5';
</script>

{#if connection === null}
	{#if methods.length === 0}
		<p class="px-1 text-muted-foreground">
			This server is not set up for Intervals.icu yet. Until then, import your rides as files.
		</p>
		<Button variant="tonal" href={resolve('/(app)/rides/import')} class="self-start">
			Import rides
		</Button>
	{:else}
		<p class="px-1 text-muted-foreground">
			A free service that collects rides from your devices. We read them from there: distance, time
			and climb, never the track.
		</p>
		<ol class="segments desktop:text-small">
			{#each steps as step, i (step)}
				<li class="flex items-center gap-4 px-4 py-2.5">
					<span class="w-4 flex-none text-center font-semibold" aria-hidden="true">{i + 1}</span>
					{step}
				</li>
			{/each}
		</ol>
		<p class="px-4 text-small text-muted-foreground">
			Rides that reach Intervals.icu through Strava can’t be read from there. Bring those with the
			<a href={resolve('/(app)/rides/import')} class="text-foreground underline">
				Strava export
			</a>.
		</p>
		<ConnectForm {methods} onlinked={refreshAll} />
	{/if}
{:else if connection.status === 'setup' || editing}
	{#key connection.account_id}
		<SetupForm
			{connection}
			{bikes}
			{units}
			onsaved={saved}
			oncancel={editing ? () => (editing = false) : undefined}
		/>
	{/key}
{:else}
	{#if revoked}
		<section role="alert" class="flex flex-col gap-1 rounded-xl bg-card px-4 py-4">
			<h2 class="text-lead font-semibold text-destructive">Intervals.icu ended our access</h2>
			<p class="pb-3 text-muted-foreground">
				New rides no longer arrive. Connect again to go on; your rides and bikes stay as they are.
			</p>
			<ConnectForm {methods} onlinked={refreshAll} />
		</section>
	{/if}

	<section aria-label="Connection" class="segments">
		<div class={row}>
			<PlugsConnectedIcon size={24} aria-hidden="true" class="flex-none" />
			<div class="min-w-0 flex-1">
				<p class="font-medium wrap-anywhere">
					{connection.account_name ?? connection.account_id}
				</p>
				<p role="status" class="text-small text-muted-foreground">
					{link.syncing ? 'Syncing. You can leave this page.' : statusLine(connection)}
				</p>
			</div>
			{#if !revoked}
				<Button
					variant="tonal"
					loading={link.syncing}
					onclick={() => void syncNow(connection)}
					class="flex-none"
				>
					<ArrowsClockwiseIcon aria-hidden="true" />Sync now
				</Button>
			{/if}
		</div>
		{#if connection.withheld_rides > 0}
			<a href={resolve('/(app)/rides/import')} class={[row, '-outline-offset-2 hover:bg-raised']}>
				<InfoIcon size={24} aria-hidden="true" class="flex-none" />
				<span class="min-w-0 flex-1">
					<span class="block font-medium">
						{connection.withheld_rides === 1
							? '1 ride could not be read'
							: `${formatCount(connection.withheld_rides)} rides could not be read`}
					</span>
					<span class="block text-small text-muted-foreground">
						Strava does not let Intervals.icu pass rides on. Connect your device to Intervals.icu
						directly, and bring older rides with the Strava export.
					</span>
				</span>
				<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
			</a>
		{/if}
	</section>

	<section aria-labelledby="gear">
		<h2 id="gear" class={heading}>Where rides go</h2>
		<ul class="segments">
			{#each connection.gear as gear (gear.key)}
				<li class={row}>
					<BicycleIcon size={24} aria-hidden="true" class="flex-none" />
					<div class="min-w-0 flex-1">
						<p class="font-medium wrap-anywhere">{gear.name ?? 'Bike without a name'}</p>
						{#if gear.unassigned_rides > 0}
							<p class="text-small text-muted-foreground">
								{gear.unassigned_rides === 1
									? '1 ride without a bike'
									: `${formatCount(gear.unassigned_rides)} rides without a bike`}
							</p>
						{/if}
					</div>
					<span class="max-w-1/2 text-right wrap-anywhere text-muted-foreground">
						{goesTo(gear.bike_id)}
					</span>
				</li>
			{/each}
			<li class={row}>
				<BicycleIcon size={24} aria-hidden="true" class="flex-none" />
				<p class="min-w-0 flex-1 font-medium">Rides without a bike</p>
				<span class="max-w-1/2 text-right wrap-anywhere text-muted-foreground">
					{goesTo(connection.without_gear_bike_id)}
				</span>
			</li>
			<li class={row}>
				<CalendarBlankIcon size={24} aria-hidden="true" class="flex-none" />
				<p class="min-w-0 flex-1 font-medium">Rides from</p>
				<span class="text-muted-foreground">
					{connection.history_from ? day(connection.history_from) : 'The beginning'}
				</span>
			</li>
		</ul>
		<Button variant="tonal" class="mt-3" onclick={() => (editing = true)}>Change</Button>
	</section>
{/if}

{#if connection !== null && !editing}
	<section aria-label="Disconnect" class="segments xl:mt-auto">
		<button
			type="button"
			onclick={disconnect}
			disabled={link.syncing}
			class={[row, 'text-left -outline-offset-2 hover:bg-raised disabled:opacity-50']}
		>
			<PlugsIcon size={24} aria-hidden="true" class="flex-none" />
			<span>
				<span class="block font-medium">Disconnect</span>
				<span class="block text-small text-muted-foreground">Rides that are here stay</span>
			</span>
		</button>
	</section>
{/if}
