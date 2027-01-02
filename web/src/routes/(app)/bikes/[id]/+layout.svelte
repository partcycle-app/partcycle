<!-- The pages of a bike share the top, its forms and, when it is retired, a note. -->
<script lang="ts">
	import { afterNavigate } from '$app/navigation';
	import BikeHeader from '#lib/components/bikes/bike-header.svelte';
	import type { BikeSheet } from '#lib/components/bikes/bike-sheet.js';
	import BikeSheets from '#lib/components/bikes/bike-sheets.svelte';
	import { wideBikeHeader } from '#lib/components/bikes/lazy.js';
	import RetiredBike from '#lib/components/bikes/retired-bike.svelte';
	import { type getPartSearch, setPartSearch } from '#lib/parts/part-search.js';
	import { formatDistance, formatHours } from '#lib/shared/format.js';
	import { movePane } from '#lib/shared/transition.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	wideBikeHeader.follow();
	const WideBikeHeader = $derived(wideBikeHeader.current);

	const bike = $derived(data.bike);
	const retiredAt = $derived(bike.retired_at);
	const units = $derived(data.user.unit_system);
	const note = $derived(
		[
			[bike.brand, bike.model].filter(Boolean).join(' '),
			formatDistance(bike.usage.distance, units),
			`${formatHours(bike.usage.moving_time)} moving`,
			bike.is_default ? 'default bike' : ''
		]
			.filter(Boolean)
			.join(', ')
	);

	const search = $state<ReturnType<typeof getPartSearch>>({ query: '', add: null });
	// Each tab starts without a search.
	afterNavigate(({ from, to }) => {
		if (from?.url.pathname !== to?.url.pathname) {
			search.query = '';
		}
	});
	setPartSearch(search);

	let sheet = $state<BikeSheet | null>(null);
	const open = (chosen: BikeSheet): void => {
		movePane(() => (sheet = chosen));
	};
</script>

<!--
	Wide screens use the whole width for the table; the pane at the right edge
	keeps its own room as long as it is open.
-->
<main
	class={[
		'flex flex-col pb-6 desktop:text-small',
		WideBikeHeader === null
			? 'mx-auto max-w-3xl gap-3 px-4 pt-7 lg:max-w-6xl lg:px-7 lg:pt-5'
			: 'max-w-440 gap-4 px-7 pt-5 has-data-pane:pr-93 2xl:has-data-pane:pr-105'
	]}
>
	{#if WideBikeHeader !== null}
		<WideBikeHeader
			{bike}
			{note}
			{units}
			bind:query={search.query}
			onadd={() => search.add?.()}
			onopen={open}
		/>
	{:else}
		<BikeHeader {bike} {note} drawn={data.overview.drawn} onopen={open} />
	{/if}

	{#if retiredAt !== null}
		<RetiredBike {bike} {retiredAt} />
	{/if}

	{@render children()}

	<BikeSheets {bike} {units} bind:open={sheet} />
</main>
