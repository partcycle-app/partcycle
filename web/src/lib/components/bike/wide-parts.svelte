<!--
  Parts of a bike on a wide screen with a mouse: drawing and figures, the
  sortable table and the pane with one part. Nothing navigates away.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import type { components } from '#lib/api/schema.js';
	import type { BikeOverview } from '#lib/bike.js';
	import { formatDistance, formatShortDate, type UnitSystem } from '#lib/format.js';
	import { getPartSearch } from '#lib/part-search.js';
	import BikeDrawing from './bike-drawing.svelte';
	import PartsWithPane from './parts-with-pane.svelte';

	let {
		bike,
		overview,
		units,
		lastRide,
		lastService
	}: {
		bike: Pick<components['schemas']['BikeDetail'], 'id' | 'bike_type'>;
		overview: BikeOverview;
		units: UnitSystem;
		lastRide: { at: Date; distance: number } | null;
		lastService: Date | null;
	} = $props();

	const now = new Date();
	const search = getPartSearch();
	const all = $derived(overview.groups.flatMap((group) => group.rows));
	const parts = $derived(all.filter((row) => !row.isBike));

	// Shallow routing keeps `page.url` as it was; the choice lives in `page.state`.
	const requested = $derived(page.state.part ?? page.url.searchParams.get('part'));
	/** The most urgent part until one is chosen; empty once the pane is closed. */
	const selected = $derived(
		requested === ''
			? null
			: ((parts.find((row) => row.id === requested) ?? overview.next ?? parts[0])?.id ?? null)
	);
	let table: { select: (id: string) => Promise<void> } | undefined = $state();

	// Hover coupling: a row lights up its part in the drawing, a part its row.
	let hoveredRow = $state<string | null>(null);
	let hoveredPart = $state<string | null>(null);
	const lit = $derived(new Set([selected, hoveredRow, hoveredPart].filter((id) => id !== null)));

	const near = $derived(units === 'metric' ? 100_000 : 96_561);
	const count = (n: number): string =>
		n === 0 ? 'None' : `${String(n)} ${n === 1 ? 'part' : 'parts'}`;
	const figures = $derived([
		{ label: 'Due', value: count(all.filter((row) => row.status === 'due').length) },
		{
			label: `Within ${formatDistance(near, units)}`,
			value: count(
				all.filter((row) => row.status !== 'due' && row.remaining !== null && row.remaining <= near)
					.length
			)
		},
		{
			label: 'Last ride',
			value:
				lastRide === null
					? 'None yet'
					: `${formatShortDate(lastRide.at, now)}, ${formatDistance(lastRide.distance, units)}`
		},
		{
			label: 'Last service',
			value: lastService === null ? 'None yet' : formatShortDate(lastService, now)
		}
	]);
</script>

<div class="flex items-center gap-8">
	<div class="w-70 flex-none 2xl:w-100">
		<!-- Bikes without a type yet get the gravel outline. -->
		<BikeDrawing
			drawing={bike.bike_type ?? 'gravel'}
			parts={overview.drawn}
			{lit}
			onhover={(id: string | null) => {
				hoveredPart = id;
			}}
			onselect={(id: string) => void table?.select(id)}
		/>
	</div>
	<dl
		class="grid flex-1 grid-cols-2 gap-segment overflow-hidden rounded-xl *:flex *:flex-col *:gap-0.5 *:rounded-xs *:bg-card *:px-4 *:py-2.5"
	>
		{#each figures as figure (figure.label)}
			<div>
				<dt class="text-muted-foreground">{figure.label}</dt>
				<dd class="text-lead leading-snug font-semibold">{figure.value}</dd>
			</div>
		{/each}
	</dl>
</div>

<section aria-label="Parts">
	{#if overview.groups.length === 0}
		<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">No parts on this bike yet.</p>
	{:else}
		<PartsWithPane
			bind:this={table}
			groups={overview.groups}
			query={search.query}
			{units}
			source={overview}
			href={resolve('/(app)/bikes/[id]', { id: bike.id })}
			{selected}
			hovered={hoveredPart}
			onhover={(id: string | null) => {
				hoveredRow = id;
			}}
		/>
	{/if}
</section>
