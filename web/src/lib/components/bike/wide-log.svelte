<!--
  Log of a bike on a wide screen: drawing and figures as on the parts tab, a
  table of the entries and the pane with one entry and its part. Forms open in
  the pane; nothing navigates away.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import type { BikeOverview } from '#lib/bike.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { showDone } from '#lib/components/sheet/done.js';
	import Segmented from '#lib/components/sheet/segmented.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { UnitSystem } from '#lib/format.js';
	import { hiddenEntries, hide, settle, unhide } from '#lib/hidden.svelte.js';
	import { hasModifier, isTaken } from '#lib/keys.js';
	import { logFigures, logLine, searchLog, type LogFilter, type LogLine } from '#lib/log.js';
	import type { AddForm, PaneForm, PartAction } from '#lib/part-action.js';
	import { sharedPartLists } from '#lib/part-page.js';
	import { getPartSearch } from '#lib/part-search.js';
	import type { Done } from '#lib/service.js';
	import { showToast } from '#lib/toast.svelte.js';
	import { withTransition } from '#lib/transition.js';
	import BikeTop from './bike-top.svelte';
	import LogTable from './log-table.svelte';
	import PartPane from './part-pane.svelte';

	type Schemas = components['schemas'];

	let {
		bike,
		overview,
		units,
		entries,
		more,
		loading,
		failure,
		source
	}: {
		bike: Pick<Schemas['BikeDetail'], 'id' | 'bike_type'>;
		overview: BikeOverview;
		units: UnitSystem;
		/** Loaded so far, newest first. */
		entries: Schemas['LogEntry'][];
		/** Loads the next page; `null` after the last one. */
		more: (() => void) | null;
		loading: boolean;
		failure: string | null;
		/** The loaded page data; the pane loads again once it changes. */
		source: object;
	} = $props();

	const now = new Date();
	const search = getPartSearch();
	const lists = sharedPartLists();
	const href = $derived(resolve('/(app)/bikes/[id]/log', { id: bike.id }));

	let filter = $state<LogFilter>('all');
	const kept = $derived(entries.filter((entry) => !hiddenEntries.ids.includes(entry.id)));
	const lines = $derived(kept.map((entry) => logLine(entry, bike.id, now)));
	const shown = $derived(searchLog(lines, filter, search.query));
	const figures = $derived(logFigures(kept, more === null, bike.id, now));

	// A search is for the whole log, not for the pages that happen to be here.
	const searching = $derived(filter !== 'all' || search.query.trim() !== '');
	$effect(() => {
		if (searching && !loading && failure === null) {
			more?.();
		}
	});

	// Shallow routing keeps `page.url` as it was; the choice lives in `page.state`.
	const requested = $derived(page.state.entry ?? page.url.searchParams.get('entry'));
	/** The latest entry until one is chosen; `null` once the pane is closed. */
	const line = $derived(
		requested === '' ? null : (lines.find((l) => l.id === requested) ?? shown[0] ?? null)
	);
	let form = $state.raw<PaneForm | AddForm | null>(null);

	// Hover coupling: a row lights up its part in the drawing, a part its rows.
	let hoveredRow = $state<string | null>(null);
	let hoveredPart = $state<string | null>(null);
	const lit = $derived(
		new Set([line?.part.id ?? null, hoveredRow, hoveredPart].filter((id) => id !== null))
	);

	/** Shows entry `id` in the pane; `null` closes it. */
	async function select(id: string | null): Promise<void> {
		// Opening and closing moves; from entry to entry it is quick, also with the keys.
		const isOpen = line !== null || form !== null;
		await (isOpen === (id !== null) ? show(id) : withTransition(() => show(id)));
	}

	async function show(id: string | null): Promise<void> {
		form = null;
		// In the URL, so reload and a shared link keep the entry.
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- resolve()d above
		await goto(id === null ? href : `${href}?entry=${id}`, {
			shallow: true,
			replace: true,
			// Empty: closed on purpose, so no entry is chosen in its place.
			state: { entry: id ?? '' }
		});
	}

	/** Selects the entry above or below in the table. */
	async function step(by: 1 | -1): Promise<void> {
		const at = shown.findIndex((l) => l.id === line?.id);
		const next = shown[at === -1 ? 0 : Math.min(Math.max(at + by, 0), shown.length - 1)];
		if (next === undefined) {
			return;
		}
		await select(next.id);
		await tick();
		const row = document.querySelector<HTMLElement>(`[data-row="${next.id}"]`);
		row?.scrollIntoView({ block: 'nearest' });
		if (row?.closest('table')?.contains(document.activeElement)) {
			row.querySelector('a')?.focus({ preventScroll: true });
		}
	}

	async function done(result: Done): Promise<void> {
		const before = new Set(entries.map((entry) => entry.id));
		showDone(result);
		await refreshAll();
		// On to what was just logged.
		const added = lines.find((l) => !before.has(l.recordId));
		if (added === undefined) {
			form = null;
		} else {
			await select(added.id);
		}
	}

	/** Deleting waits behind the Undo toast: the API cannot bring an entry back. */
	async function remove(gone: LogLine): Promise<void> {
		const id = gone.recordId;
		const at = shown.findIndex((l) => l.id === gone.id);
		const next = shown[at + 1] ?? shown[at - 1];
		hide(hiddenEntries, id);
		showToast(
			gone.kind === 'service' ? 'Deleted service' : 'Deleted measurement',
			{
				label: 'Undo',
				run: () => {
					unhide(hiddenEntries, id);
				}
			},
			() => {
				const options = { params: { path: { id } }, keepalive: true };
				return settle(
					hiddenEntries,
					id,
					() =>
						gone.kind === 'service'
							? api.DELETE('/v1/services/{id}', options)
							: api.DELETE('/v1/measurements/{id}', options),
					'The entry could not be deleted. It is back in the log.'
				);
			}
		);
		await select(next?.id ?? null);
	}

	function act(action: PartAction): void {
		const row = overview.groups.flatMap((group) => group.rows).find((r) => r.id === line?.part.id);
		if (row !== undefined && (action === 'service' ? row.serviceable : !row.isBike)) {
			form = { id: row.id, action, kind: null, isBike: row.isBike };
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
		if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
			event.preventDefault();
			void step(event.key === 'ArrowDown' ? 1 : -1);
		} else if (event.key === 'Escape') {
			void select(null);
		} else if (event.key.toLowerCase() === 'l') {
			event.preventDefault();
			act('service');
		} else if (event.key.toLowerCase() === 's') {
			event.preventDefault();
			act('swap');
		}
	}

	/** A part picked in the drawing shows what happened to it last. */
	function pick(id: string): void {
		const latest = shown.find((l) => l.part.id === id);
		if (latest !== undefined) {
			void select(latest.id);
		}
	}

	const filters: { value: LogFilter; label: string }[] = [
		{ value: 'all', label: 'All' },
		{ value: 'service', label: 'Services' },
		{ value: 'measurement', label: 'Measurements' },
		{ value: 'parts', label: 'Parts changed' }
	];
</script>

<svelte:window {onkeydown} />

<BikeTop
	type={bike.bike_type}
	parts={overview.drawn}
	{figures}
	{lit}
	onhover={(id: string | null) => {
		hoveredPart = id;
	}}
	onselect={pick}
/>

<section aria-label="Log" class="flex flex-col gap-2">
	<div class="self-start">
		<Segmented label="Show" options={filters} bind:value={filter} />
	</div>
	{#if shown.length > 0}
		<LogTable
			lines={shown}
			{href}
			selected={line?.id ?? null}
			hovered={hoveredPart}
			onselect={(id: string) => void select(id)}
			onhover={(id: string | null) => {
				hoveredRow = id;
			}}
		/>
	{:else if more === null || !searching}
		<p role="status" class="rounded-xl bg-card px-4 py-5 text-muted-foreground">
			{#if search.query.trim() !== ''}
				Nothing in the log matches “{search.query}”.
			{:else if searching}
				None logged on this bike yet.
			{:else}
				Nothing logged on this bike yet.
			{/if}
		</p>
	{/if}
	{#if more !== null}
		<Button variant="tonal" onclick={more} {loading} class="self-start">Load more</Button>
	{/if}
	{#if failure !== null}
		<FormError message={failure} />
	{/if}
</section>

{#if line !== null || form !== null}
	<PartPane
		selected={line === null || line.part.isBike ? null : line.part.id}
		entry={line}
		{form}
		lists={() => lists(source)}
		{units}
		onaction={(next: PaneForm) => {
			form = next;
		}}
		onadd={(next: AddForm) => {
			form = next;
		}}
		oncancel={() => {
			form = null;
		}}
		onclose={() => void select(null)}
		ondone={(result: Done) => void done(result)}
		ondelete={(gone: LogLine) => void remove(gone)}
	/>
{/if}
