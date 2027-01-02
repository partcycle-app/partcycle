<!--
  The table of rides on a wide screen with the pane at the right edge, for all
  bikes or for one. Choosing and the keys work the same; nothing navigates away.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import type { components } from '#lib/api/schema.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { replacedRides } from '#lib/shared/hidden.svelte.js';
	import { hasModifier, isTaken } from '#lib/shared/keys.js';
	import { byPeriod } from '#lib/rides/rides.js';
	import { withTransition } from '#lib/shared/transition.js';
	import RidePane from './ride-pane.svelte';
	import RideTable from './ride-table.svelte';

	type Schemas = components['schemas'];

	let {
		rides,
		bikeName,
		bikes,
		units,
		source,
		href,
		onchanged
	}: {
		/** Newest first. */
		rides: Schemas['Activity'][];
		/** Leave out where all rides are of one bike. */
		bikeName?: (id: string | null) => string | null;
		/** To choose from in the pane. */
		bikes: Schemas['Bike'][];
		units: UnitSystem;
		/** The loaded page data; the pane loads again once it changes. */
		source: object;
		/** The page's own address; the chosen ride is added to it. */
		href: string;
		onchanged: (ride: Schemas['Activity']) => Promise<void>;
	} = $props();

	// Shallow routing keeps `page.url` as it was; the choice lives in `page.state`.
	const requested = $derived(page.state.ride ?? page.url.searchParams.get('ride'));
	/** The latest ride until one is chosen; empty once the pane is closed. */
	const selected = $derived.by(() => {
		const id = requested === '' ? null : (requested ?? rides[0]?.id ?? null);
		return id === null ? null : (replacedRides.by[id] ?? id);
	});

	// The address, too: a reload would ask for the ride that is gone.
	$effect(() => {
		const ride = replacedRides.by[requested ?? ''];
		if (ride !== undefined) {
			void show(ride);
		}
	});

	/** Shows ride `id` in the pane; `null` closes it. */
	async function select(id: string | null): Promise<void> {
		// Opening and closing moves; from ride to ride it is quick, also with the keys.
		const isOpen = selected !== null;
		await (isOpen === (id !== null) ? show(id) : withTransition(() => show(id)));
	}

	async function show(id: string | null): Promise<void> {
		// In the URL, so reload and a shared link keep the ride.
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- the page resolve()s it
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

	async function changed(ride: Schemas['Activity']): Promise<void> {
		await onchanged(ride);
		// Moved off the one bike this table is about: on to the next ride.
		if (bikeName === undefined && !rides.some((r) => r.id === ride.id)) {
			await onremoved(ride);
		}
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

<RideTable
	periods={byPeriod(rides)}
	{bikeName}
	{units}
	{selected}
	onselect={(id: string) => void select(id)}
/>

{#if selected !== null}
	<RidePane
		{selected}
		{source}
		{bikes}
		{units}
		onclose={() => void select(null)}
		onchanged={changed}
		{onremoved}
	/>
{/if}
