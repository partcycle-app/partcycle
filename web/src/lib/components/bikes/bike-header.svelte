<!-- Top of the pages of a bike on narrow screens: title, drawing and tabs. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import type { components } from '#lib/api/schema.js';
	import BikeDrawing from '#lib/components/parts/drawing/bike-drawing.svelte';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import type { PartOnBike } from '#lib/parts/drawn.js';
	import { besideMenu } from '#lib/shared/wide.js';
	import BikeMenu from './bike-menu.svelte';
	import type { BikeSheet } from './bike-sheet.js';
	import BikeTabs from './bike-tabs.svelte';

	let {
		bike,
		note,
		drawn,
		onopen
	}: {
		bike: components['schemas']['Bike'];
		/** What it is and how far it has been ridden. */
		note: string;
		drawn: PartOnBike[];
		onopen: (sheet: BikeSheet) => void;
	} = $props();
</script>

<PageHeader
	title={bike.name}
	back={{
		href: resolve('/(app)'),
		leaving: resolve('/(app)/bikes/[id]', { id: bike.id }),
		phone: true
	}}
	{note}
>
	{#snippet actions()}<BikeMenu {bike} {onopen} />{/snippet}
</PageHeader>
{#if !besideMenu.current}
	<div class="mx-auto w-full max-w-67.5">
		<!-- Bikes without a type yet get the gravel outline. -->
		<BikeDrawing drawing={bike.bike_type ?? 'gravel'} parts={drawn} />
	</div>
{/if}

<BikeTabs id={bike.id} />
