<!-- Top of the pages of a bike on wide screens: everything in one row. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { PlusIcon, UploadSimpleIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import { ComingSoonSearch } from '#lib/components/coming-soon/index.js';
	import PartSearch from '#lib/components/parts/part-search.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatDistance, type UnitSystem } from '#lib/shared/format.js';
	import BikeMenu from './bike-menu.svelte';
	import type { BikeSheet } from './bike-sheet.js';
	import BikeTabs from './bike-tabs.svelte';

	let {
		bike,
		note,
		units,
		query = $bindable(),
		onadd,
		onopen
	}: {
		bike: components['schemas']['Bike'];
		/** What it is and how far it has been ridden. */
		note: string;
		units: UnitSystem;
		/** Search in the tab. */
		query: string;
		/** Opens the form for a new part on this bike. */
		onadd: () => void;
		onopen: (sheet: BikeSheet) => void;
	} = $props();

	const current = $derived(
		page.route.id === '/(app)/bikes/[id]/log'
			? 'log'
			: page.route.id === '/(app)/bikes/[id]/rides'
				? 'rides'
				: 'parts'
	);
</script>

<header
	class="flex min-h-12 flex-wrap items-center gap-x-5 gap-y-2 [view-transition-name:bike-header]"
>
	<h1 class="text-heading leading-tight font-semibold tracking-tight wrap-anywhere">
		{bike.name}
	</h1>
	<p class="text-muted-foreground" title={note}>{formatDistance(bike.usage.distance, units)}</p>
	<BikeTabs id={bike.id} />
	{#if current === 'rides'}
		<div class="ml-auto max-w-64 min-w-40 flex-1">
			<ComingSoonSearch label="Search rides" />
		</div>
		<Button href={resolve('/(app)/rides/import')} variant="tonal">
			<UploadSimpleIcon aria-hidden="true" />Import
		</Button>
	{:else}
		<div class="ml-auto max-w-60 min-w-40 flex-1">
			<PartSearch label={current === 'log' ? 'Search log' : 'Search parts'} bind:value={query} />
		</div>
		{#if current === 'parts' && bike.retired_at === null}
			<Button variant="tonal" onclick={onadd}>
				<PlusIcon aria-hidden="true" />Add part
			</Button>
		{/if}
	{/if}
	<BikeMenu {bike} {onopen} />
</header>
