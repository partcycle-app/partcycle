<!-- Right side of the wide rides page: the selected ride. Only the pane loads. -->
<script lang="ts">
	import { XIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import { delayed, LoadingBar } from '#lib/components/loading/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import Kbd from '#lib/components/ui/kbd.svelte';
	import type { UnitSystem } from '#lib/format.js';
	import { loadRideView, type RideView } from '#lib/ride-page.js';
	import { rideWhen } from '#lib/rides.js';
	import RideDetail from './ride-detail.svelte';

	type Schemas = components['schemas'];

	let {
		selected,
		source,
		bikes,
		units,
		onclose,
		onchanged,
		onremoved
	}: {
		selected: string;
		/** The loaded page data; the ride loads again once it changes. */
		source: object;
		bikes: Schemas['Bike'][];
		units: UnitSystem;
		onclose: () => void;
		onchanged: (ride: Schemas['Activity']) => Promise<void>;
		onremoved: (ride: Schemas['Activity']) => Promise<void>;
	} = $props();

	let loaded = $state.raw<{ view: RideView; source: object } | null>(null);
	let failed = $state(false);

	$effect(() => {
		const wanted = { id: selected, source };
		let current = true;
		failed = false;
		loadRideView(fetch, wanted.id).then(
			(view) => {
				// A later choice wins over a slow answer.
				if (current) {
					loaded = { view, source: wanted.source };
				}
			},
			() => {
				if (current) {
					failed = true;
				}
			}
		);
		return () => {
			current = false;
		};
	});

	const loading = $derived(
		!failed && (loaded?.view.ride.id !== selected || loaded.source !== source)
	);
	const slow = delayed(() => loading);
</script>

<aside
	data-pane
	aria-labelledby="ride-title"
	aria-busy={loading}
	class="fixed inset-y-0 right-0 flex w-86 flex-col overflow-y-auto bg-panel 2xl:w-98"
>
	{#if slow.current}
		<LoadingBar class="absolute inset-x-0 top-0" />
	{/if}
	<Button
		variant="ghost"
		size="icon"
		aria-label="Close"
		class="absolute top-4 right-4"
		onclick={onclose}
	>
		<XIcon class="size-5" aria-hidden="true" />
	</Button>

	<div class="flex flex-1 flex-col gap-4 p-6 pt-5">
		{#if failed}
			<p id="ride-title" class="pr-12 text-destructive">
				Couldn't load this ride. Reload to try again.
			</p>
		{:else if loaded !== null}
			{const { view } = $derived(loaded)}
			<header class="pr-12">
				<h2 id="ride-title" class="text-title font-semibold wrap-anywhere">
					{view.ride.name ?? 'Ride'}
				</h2>
				<p class="text-small text-muted-foreground">{rideWhen(view.ride)}</p>
			</header>
			<RideDetail {view} {bikes} {units} panel {onchanged} {onremoved} />
		{/if}
	</div>

	<p
		class="sticky bottom-0 hidden items-center gap-x-3 bg-panel px-6 py-3 text-small text-muted-foreground desktop:flex"
	>
		<span class="flex items-center gap-1"><Kbd>↑</Kbd><Kbd>↓</Kbd> Select</span>
		<span class="flex items-center gap-1"><Kbd>Esc</Kbd> Close</span>
	</p>
</aside>
