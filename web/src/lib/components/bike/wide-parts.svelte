<!--
  Parts of a bike on a wide screen with a mouse: drawing and figures, the
  sortable table and the pane with one part. Nothing navigates away.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import type { components } from '#lib/api/schema.js';
	import type { BikeOverview } from '#lib/bike.js';
	import { formatDistance, formatShortDate, type UnitSystem } from '#lib/format.js';
	import { hasModifier, isTaken } from '#lib/keys.js';
	import type { PaneForm, PartAction } from '#lib/part-action.js';
	import { loadPartLists, type PartLists } from '#lib/part-page.js';
	import { getPartSearch } from '#lib/part-search.js';
	import type { Done } from '#lib/service.js';
	import { showDone } from '#lib/components/sheet/done.js';
	import { searchGroups, sortRows, type Sort } from '#lib/table.js';
	import BikeDrawing from './bike-drawing.svelte';
	import PartPane from './part-pane.svelte';
	import PartTable from './part-table.svelte';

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

	let sort = $state<Sort | null>(null);
	const groups = $derived.by(() => {
		const found = searchGroups(overview.groups, search.query);
		if (sort === null || found.length === 0) {
			return found;
		}
		const rows = sortRows(
			found.flatMap((group) => group.rows),
			sort
		);
		return [{ key: 'all', label: null, rows }];
	});

	// Shallow routing keeps `page.url` as it was; the choice lives in `page.state`.
	const requested = $derived(page.state.part ?? page.url.searchParams.get('part'));
	/** The most urgent part until one is chosen. */
	const selected = $derived(
		(parts.find((row) => row.id === requested) ?? overview.next ?? parts[0])?.id ?? null
	);
	let paneOpen = $state(true);
	let form = $state.raw<PaneForm | null>(null);

	// Loaded once for all parts, and again after a change to the bike.
	let loaded: { overview: BikeOverview; lists: Promise<PartLists> } | null = null;
	function lists(): Promise<PartLists> {
		if (loaded?.overview !== overview) {
			loaded = { overview, lists: loadPartLists(fetch) };
		}
		return loaded.lists;
	}

	async function select(id: string): Promise<void> {
		paneOpen = true;
		form = null;
		// In the URL, so reload and a shared link keep the part.
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- the path is resolve()d
		await goto(resolve('/(app)/bikes/[id]', { id: bike.id }) + `?part=${id}`, {
			shallow: true,
			replace: true,
			state: { part: id }
		});
	}

	async function open(next: PaneForm): Promise<void> {
		// The part stays selected behind its form; the bike itself is no part.
		if (next.id !== selected && next.id !== bike.id) {
			await select(next.id);
		}
		paneOpen = true;
		form = next;
	}

	async function done(result: Done): Promise<void> {
		showDone(result);
		await refreshAll();
		form = null;
		if (result.part !== undefined) {
			await select(result.part);
		}
	}

	function act(action: PartAction): void {
		const row = parts.find((r) => r.id === selected);
		if (row !== undefined && (action !== 'service' || row.serviceable)) {
			void open({ id: row.id, action, kind: null });
		}
	}

	/** Selects the part above or below in the table as it is sorted now. */
	async function step(by: 1 | -1): Promise<void> {
		const rows = groups.flatMap((group) => group.rows).filter((row) => !row.isBike);
		const at = rows.findIndex((row) => row.id === selected);
		const next = rows[at === -1 ? 0 : Math.min(Math.max(at + by, 0), rows.length - 1)];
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
		if (form !== null) {
			if (event.key === 'Escape' && !event.defaultPrevented) {
				form = null;
			}
			return;
		}
		if (isTaken(event) || hasModifier(event)) {
			return;
		}
		switch (event.key) {
			case 'ArrowDown':
			case 'ArrowUp':
				event.preventDefault();
				void step(event.key === 'ArrowDown' ? 1 : -1);
				break;
			case 'l':
			case 'L':
				event.preventDefault();
				act('service');
				break;
			case 's':
			case 'S':
				event.preventDefault();
				act('swap');
				break;
			case 'Escape':
				paneOpen = false;
				break;
			default:
				break;
		}
	}

	// Hover coupling: a row lights up its part in the drawing, a part its row.
	let hoveredRow = $state<string | null>(null);
	let hoveredPart = $state<string | null>(null);
	const lit = $derived(
		new Set([paneOpen ? selected : null, hoveredRow, hoveredPart].filter((id) => id !== null))
	);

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

<svelte:window {onkeydown} />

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
			onselect={(id: string) => void select(id)}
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
	{#if all.length === 0}
		<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">No parts on this bike yet.</p>
	{:else if groups.length === 0}
		<p role="status" class="rounded-xl bg-card px-4 py-5 text-muted-foreground">
			No part matches “{search.query}”.
		</p>
	{:else}
		<PartTable
			{groups}
			bind:sort
			{units}
			selected={paneOpen ? selected : null}
			hovered={hoveredPart}
			onselect={(id: string) => void select(id)}
			onhover={(id: string | null) => {
				hoveredRow = id;
			}}
			onaction={(id: string, action: PartAction) => void open({ id, action, kind: null })}
		/>
	{/if}
</section>

{#if paneOpen && (selected !== null || form !== null)}
	<PartPane
		{selected}
		{form}
		{lists}
		{units}
		onselect={(id: string) => void select(id)}
		onaction={(next: PaneForm) => void open(next)}
		oncancel={() => {
			form = null;
		}}
		onclose={() => {
			form = null;
			paneOpen = false;
		}}
		ondone={(result: Done) => void done(result)}
	/>
{/if}
