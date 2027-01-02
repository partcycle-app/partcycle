<!--
  Parts of a bike on a wide screen with a mouse: drawing and figures, the
  sortable table and the pane with one part. Nothing navigates away.
-->
<script lang="ts">
	import { afterNavigate, goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import type { components } from '#lib/api/schema.js';
	import { byLeft } from '#lib/parts/rows.js';
	import type { BikeOverview } from '#lib/bikes/bike.js';
	import { formatDistance, formatShortDate, type UnitSystem } from '#lib/shared/format.js';
	import { formOf, type AddForm, type PaneForm } from '#lib/parts/part-action.js';
	import { getPartSearch } from '#lib/parts/part-search.js';
	import BikeTop from './bike-top.svelte';
	import NoParts from './no-parts.svelte';
	import PartsWithPane from '#lib/components/parts/parts-with-pane.svelte';

	let {
		bike,
		overview,
		units,
		lastRide,
		lastService
	}: {
		bike: Pick<components['schemas']['BikeDetail'], 'id' | 'bike_type' | 'retired_at'>;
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
	// Not `overview.next`: that can be the bike itself, which has no details.
	const urgent = $derived(byLeft(parts.filter((row) => row.status === 'due'))[0]);
	/** The most urgent part until one is chosen; empty once the pane is closed. */
	const selected = $derived(
		requested === ''
			? null
			: ((parts.find((row) => row.id === requested) ?? urgent ?? parts[0])?.id ?? null)
	);
	let table:
		| {
				select: (id: string) => Promise<void>;
				open: (form: PaneForm) => Promise<void>;
				fill: (form: AddForm) => void;
		  }
		| undefined = $state();

	// "Add part" in the header opens the form beside the table.
	$effect(() => {
		const { id } = bike;
		search.add = () => table?.fill({ action: 'add', type: null, place: null, bike: id });
		return () => {
			search.add = null;
		};
	});

	// A form for the bike itself by its address opens in the pane.
	afterNavigate(({ to }) => {
		const form = to === null ? null : formOf(to.url.searchParams, bike.id);
		if (form === null) {
			return;
		}
		void table?.open({ ...form, isBike: true });
		// Off the address again, or a reload would bring back a form that was closed.
		void goto(resolve('/(app)/bikes/[id]', { id: bike.id }), { shallow: true, replace: true });
	});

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

<BikeTop
	type={bike.bike_type}
	parts={overview.drawn}
	{figures}
	{lit}
	onhover={(id: string | null) => {
		hoveredPart = id;
	}}
	onselect={(id: string) => void table?.select(id)}
/>

<section aria-label="Parts" class="flex flex-col gap-4">
	{#if overview.parts === 0}
		<NoParts {bike} />
	{/if}
	{#if overview.groups.length > 0}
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
