<!--
  Intervals.icu, the source that brings rides on its own: connect, match the
  bikes, then its state with "Sync now" and the way out. A page of its own, or
  the pane beside the settings on wide screens.
-->
<script lang="ts">
	import { onMount } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import {
		ArrowsClockwiseIcon,
		BicycleIcon,
		CalendarBlankIcon,
		CaretRightIcon,
		InfoIcon,
		PlugsConnectedIcon,
		PlugsIcon,
		XIcon
	} from 'phosphor-svelte';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import SidePane from '#lib/components/ui/side-pane.svelte';
	import { ConnectForm, SetupForm } from '#lib/components/imports/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatShortDate } from '#lib/shared/format.js';
	import { hasModifier, isTaken } from '#lib/shared/keys.js';
	import { isRevoked, statusLine } from '#lib/imports/intervals.js';
	import { connectionOf, disconnect, link, syncNow, watchSync } from '#lib/imports/sync.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const methods = $derived(data.integration.methods);
	const connection = $derived(connectionOf(data.integration));
	const revoked = $derived(connection !== null && isRevoked(connection));
	let editing = $state(false);

	// Wide screens show it in the pane beside the settings (see the layout).
	const wide = new MediaQuery('min-width: 80rem');

	function onkeydown(event: KeyboardEvent): void {
		if (!wide.current || event.key !== 'Escape' || isTaken(event) || hasModifier(event)) {
			return;
		}
		if (editing) {
			editing = false;
		} else {
			void goto(resolve('/(app)/more'), { reset: false });
		}
	}

	const names = $derived(new Map(data.bikes.map((bike) => [bike.id, bike.name])));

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

<svelte:head>
	<title>Intervals.icu</title>
</svelte:head>

<svelte:window {onkeydown} />

{#if wide.current}
	<SidePane aria-labelledby="intervals-title" class="gap-4.5 p-6 pt-5 desktop:text-small">
		<header class="flex items-center justify-between gap-3">
			<h2 id="intervals-title" class="text-title font-semibold">Intervals.icu</h2>
			<Button
				href={resolve('/(app)/more')}
				variant="ghost"
				size="icon"
				aria-label="Close"
				class="-mr-2 flex-none"
				data-sveltekit-noscroll
			>
				<XIcon class="size-5" aria-hidden="true" />
			</Button>
		</header>
		{@render content()}
	</SidePane>
{:else}
	<main class="mx-auto flex max-w-3xl flex-col gap-4.5 px-4 pt-7 pb-6">
		<PageHeader title="Intervals.icu" back={{ href: resolve('/(app)/more'), label: 'Settings' }} />
		{@render content()}
	</main>
{/if}

{#snippet content()}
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
				A free service that collects rides from your devices. We read them from there: distance,
				time and climb, never the track.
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
				bikes={data.bikes}
				units={data.user.unit_system}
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
								: `${connection.withheld_rides.toLocaleString('en-US')} rides could not be read`}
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
										: `${gear.unassigned_rides.toLocaleString('en-US')} rides without a bike`}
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
		<section aria-label="Disconnect" class={['segments', wide.current && 'mt-auto']}>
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
{/snippet}
