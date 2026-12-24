<!--
  Rides on a wide screen: a table by week and month and the pane with one
  ride. Nothing navigates away.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { UploadSimpleIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import { ComingSoonSearch } from '#lib/components/coming-soon/index.js';
	import { SyncButton } from '#lib/components/intervals/index.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import Segmented from '#lib/components/sheet/segmented.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { UnitSystem } from '#lib/format.js';
	import { hasModifier, isTaken } from '#lib/keys.js';
	import { byPeriod } from '#lib/rides.js';
	import { withTransition } from '#lib/transition.js';
	import RidePane from './ride-pane.svelte';
	import RideTable from './ride-table.svelte';
	import SameRide from './same-ride.svelte';

	type Schemas = components['schemas'];

	let {
		rides,
		conflicts,
		bikes,
		bikeOptions,
		filter = $bindable(),
		more,
		loading,
		failure,
		units,
		intervals,
		source,
		onchanged
	}: {
		/** Loaded so far, newest first. */
		rides: Schemas['Activity'][];
		conflicts: Schemas['ActivityConflict'][];
		bikes: Schemas['Bike'][];
		bikeOptions: { value: string; label: string }[];
		/** One of `bikeOptions`. */
		filter: string;
		/** Loads the next page; `null` after the last one. */
		more: (() => void) | null;
		loading: boolean;
		failure: string | null;
		units: UnitSystem;
		intervals: Schemas['Integration'] | null;
		/** The loaded page data; the pane loads again once it changes. */
		source: object;
		onchanged: (ride: Schemas['Activity']) => Promise<void>;
	} = $props();

	const names = $derived(new Map(bikes.map((bike) => [bike.id, bike.name])));

	// Shallow routing keeps `page.url` as it was; the choice lives in `page.state`.
	const requested = $derived(page.state.ride ?? page.url.searchParams.get('ride'));
	/** The latest ride until one is chosen; empty once the pane is closed. */
	const selected = $derived(requested === '' ? null : (requested ?? rides[0]?.id ?? null));

	function bikeName(id: string | null | undefined): string | null {
		return id === null || id === undefined ? null : (names.get(id) ?? null);
	}

	/** Shows ride `id` in the pane; `null` closes it. */
	async function select(id: string | null): Promise<void> {
		// Opening and closing moves; from ride to ride it is quick, also with the keys.
		const isOpen = selected !== null;
		await (isOpen === (id !== null) ? show(id) : withTransition(() => show(id)));
	}

	async function show(id: string | null): Promise<void> {
		const href = resolve('/(app)/rides');
		// In the URL, so reload and a shared link keep the ride.
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- resolve()d above
		await goto(id === null ? href : `${href}?ride=${id}`, {
			shallow: true,
			replace: true,
			// Empty: closed on purpose, so no ride is chosen in its place.
			state: { ride: id ?? '' }
		});
	}

	/** The next older ride takes the place of a deleted one, else the oldest left. */
	async function onremoved(gone: Schemas['Activity']): Promise<void> {
		const older = rides.find((ride) => ride.started_at < gone.started_at);
		await select((older ?? rides.at(-1))?.id ?? null);
	}

	/** Selects the ride above or below. */
	async function step(by: 1 | -1): Promise<void> {
		const at = rides.findIndex((ride) => ride.id === selected);
		const next = rides[at === -1 ? 0 : Math.min(Math.max(at + by, 0), rides.length - 1)];
		if (next === undefined) {
			return;
		}
		await select(next.id);
		await tick();
		const line = document.querySelector<HTMLElement>(`[data-row="${next.id}"]`);
		line?.scrollIntoView({ block: 'nearest' });
		if (line?.closest('table')?.contains(document.activeElement)) {
			line.querySelector('a')?.focus({ preventScroll: true });
		}
	}

	function onkeydown(event: KeyboardEvent): void {
		if (isTaken(event) || hasModifier(event)) {
			return;
		}
		if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
			event.preventDefault();
			void step(event.key === 'ArrowDown' ? 1 : -1);
		} else if (event.key === 'Escape') {
			void select(null);
		}
	}
</script>

<svelte:window {onkeydown} />

<main
	class="flex flex-col gap-5 px-7 pt-5 pb-6 has-data-pane:pr-93 2xl:has-data-pane:pr-105 desktop:text-small"
>
	<header class="flex min-h-12 items-center gap-5">
		<h1 class="text-heading leading-tight font-semibold tracking-tight">Rides</h1>
		<div class="ml-auto w-64"><ComingSoonSearch label="Search rides" /></div>
		<SyncButton integration={intervals} />
		<Button href={resolve('/(app)/rides/import')} variant="tonal">
			<UploadSimpleIcon aria-hidden="true" />Import
		</Button>
	</header>

	{#each conflicts as conflict (conflict.id)}
		<SameRide {conflict} bikeName={bikeName(conflict.existing[0]?.bike_id)} {units} wide />
	{/each}

	<div class="flex flex-col gap-2">
		{#if bikes.length > 0}
			<div class="overflow-x-auto rounded-full">
				<div class="w-max">
					<Segmented label="Bike" options={bikeOptions} bind:value={filter} />
				</div>
			</div>
		{/if}
		{#if rides.length > 0}
			<RideTable
				periods={byPeriod(rides)}
				{bikeName}
				{units}
				{selected}
				onselect={(id: string) => void select(id)}
			/>
		{:else if !loading && failure === null}
			<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">No rides here.</p>
		{/if}
	</div>
	{#if more !== null}
		<Button variant="tonal" onclick={more} {loading} class="self-start">Load more</Button>
	{/if}
	{#if failure !== null}
		<FormError message={failure} />
	{/if}

	{#if selected !== null}
		<RidePane
			{selected}
			{source}
			{bikes}
			{units}
			onclose={() => void select(null)}
			{onchanged}
			{onremoved}
		/>
	{/if}
</main>
