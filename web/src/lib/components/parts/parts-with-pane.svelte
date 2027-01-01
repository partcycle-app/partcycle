<!--
  The parts table of a wide screen with the pane at the right edge: choosing,
  sorting and the keys work the same on a bike and in the garage. Nothing
  navigates away; forms open in the pane.
-->
<script lang="ts">
	import { tick, type Snippet } from 'svelte';
	import { goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import type { FreeSlot, PartGroup } from '#lib/parts/rows.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { hasModifier, isCovered, isTaken } from '#lib/shared/keys.js';
	import { placeKey } from '#lib/parts/mounting.js';
	import type { AddForm, PaneForm, PartAction } from '#lib/parts/part-action.js';
	import { sharedPartLists } from '#lib/parts/part-page.js';
	import type { Done } from '#lib/shared/undo.js';
	import { showDone } from '#lib/components/service/done.js';
	import { searchGroups, sortRows, type Sort, type SortKey } from '#lib/parts/table.js';
	import { withTransition } from '#lib/shared/transition.js';
	import PartPane from './part-pane.svelte';
	import PartTable from './part-table.svelte';

	let {
		groups,
		columns,
		query,
		units,
		source,
		href,
		selected,
		hovered = null,
		onhover,
		idle
	}: {
		groups: (Pick<PartGroup, 'rows'> & {
			key: string;
			label: string | null;
			free?: FreeSlot[];
		})[];
		columns?: SortKey[];
		/** From the search field. */
		query: string;
		units: UnitSystem;
		/** The loaded page data; what the pane shows loads again once it changes. */
		source: object;
		/** The page's own address; the chosen part is added to it. */
		href: string;
		/** `null` while no part is chosen or the pane is closed. */
		selected: string | null;
		/** Part under the pointer elsewhere, e.g. in the drawing. */
		hovered?: string | null;
		onhover?: (id: string | null) => void;
		/** In place of the pane while no part is chosen. */
		idle?: Snippet;
	} = $props();

	let sort = $state<Sort | null>(null);
	const rows = $derived(groups.flatMap((group) => group.rows));
	const hasFree = $derived(groups.some((group) => (group.free ?? []).length > 0));
	const shown = $derived.by(() => {
		// A search is for parts, not for spots without one.
		const found = searchGroups(groups, query).map((group) =>
			query.trim() === '' ? group : { ...group, free: [] }
		);
		if (sort === null || found.length === 0) {
			return found;
		}
		const sorted = sortRows(
			found.flatMap((group) => group.rows),
			sort
		);
		return [{ key: 'all', label: null, rows: sorted }];
	});

	let form = $state.raw<PaneForm | AddForm | null>(null);

	const lists = sharedPartLists();

	/**
	 * The parts that the one in the pane was opened from, the wheel of a tire,
	 * the last one at the end. Only what is opened in the pane adds to it.
	 */
	let trail = $state.raw<string[]>([]);

	/** Shows part `id` in the pane; `null` closes it. */
	export async function select(id: string | null): Promise<void> {
		// The same part again is no new start.
		await turnTo(id, id === selected ? trail : []);
	}

	async function turnTo(id: string | null, from: string[]): Promise<void> {
		trail = from;
		// Opening and closing moves; from part to part it is quick, also with the keys.
		const isOpen = selected !== null || form !== null;
		await (isOpen === (id !== null) ? show(id) : withTransition(() => show(id)));
	}

	/** Opens a part mounted on the one in the pane. */
	async function goInto(id: string): Promise<void> {
		await turnTo(id, selected === null ? [] : [...trail, selected]);
	}

	function back(): void {
		const last = trail.at(-1);
		if (last !== undefined) {
			void turnTo(last, trail.slice(0, -1));
		}
	}

	/** Ends once the clicks so far have shown their part. */
	let picked: Promise<unknown> = Promise.resolve();

	function pick(id: string): void {
		picked = Promise.all([picked, select(id)]);
	}

	/** To the page of a part; a selection still on its way would call that off. */
	async function openPage(id: string): Promise<void> {
		await picked;
		await goto(resolve('/(app)/parts/[id]', { id }));
	}

	async function show(id: string | null): Promise<void> {
		// In the URL, so reload and a shared link keep the part.
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- the page resolve()s it
		await goto(id === null ? href : `${href}?part=${id}`, {
			shallow: true,
			replace: true,
			// Empty: closed on purpose, so no part is chosen in its place.
			state: { part: id ?? '' }
		});
		// Only now, or the pane would load the part it is leaving.
		form = null;
	}

	/** `within`: from the pane, which may be about a part mounted on the one shown. */
	export async function open(next: PaneForm, within = false): Promise<void> {
		// The part stays selected behind its form; a bike itself is no part.
		const isBike = next.isBike === true || rows.some((row) => row.id === next.id && row.isBike);
		if (next.id !== selected && !isBike && rows.some((row) => row.id === next.id)) {
			await (within ? goInto(next.id) : select(next.id));
		}
		form = { ...next, isBike };
	}

	/** Opens the form for a new part, for a spot on the bike or with a free choice. */
	export function add(free?: FreeSlot): void {
		fill({
			action: 'add',
			type: free?.type ?? null,
			place: free === undefined ? null : placeKey(free.parent, free.slot)
		});
	}

	/** Opens the form for a new part with what is known of it. */
	export function fill(next: AddForm): void {
		trail = [];
		form = next;
	}

	async function done(result: Done): Promise<void> {
		showDone(result);
		if (result.gone === true) {
			// Closed first: the pane cannot load a part that is gone.
			await select(null);
		}
		await refreshAll();
		form = null;
		if (result.part !== undefined) {
			// A part that was swapped in hangs where the old one did.
			await turnTo(result.part, trail);
		}
	}

	function act(action: PartAction): void {
		const row = rows.find((r) => r.id === selected);
		if (row === undefined) {
			return;
		}
		const can =
			action === 'service'
				? row.serviceable
				: action === 'mount'
					? row.mountable === true
					: row.mounted !== false;
		if (can) {
			void open({ id: row.id, action, kind: null });
		}
	}

	/** Selects the part above or below in the table as it is sorted now. */
	async function step(by: 1 | -1): Promise<void> {
		const list = shown.flatMap((group) => group.rows).filter((row) => !row.isBike);
		const at = list.findIndex((row) => row.id === selected);
		const next = list[at === -1 ? 0 : Math.min(Math.max(at + by, 0), list.length - 1)];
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
			if (event.key === 'Escape' && !event.defaultPrevented && !isCovered()) {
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
			case 'm':
			case 'M':
				event.preventDefault();
				act('mount');
				break;
			case 'Escape':
				void select(null);
				break;
			default:
				break;
		}
	}
</script>

<svelte:window {onkeydown} />

{#if rows.length > 0 && shown.length === 0}
	<p role="status" class="rounded-xl bg-card px-4 py-5 text-muted-foreground">
		No part matches “{query}”.
	</p>
{:else if rows.length > 0 || hasFree}
	<PartTable
		groups={shown}
		{columns}
		bind:sort
		{units}
		{selected}
		{hovered}
		onselect={pick}
		onopen={(id: string) => void openPage(id)}
		{onhover}
		onaction={(id: string, action: PartAction) => void open({ id, action, kind: null })}
		onadd={add}
	/>
{/if}

{#if selected !== null || form !== null}
	<PartPane
		{selected}
		{form}
		lists={() => lists(source)}
		{units}
		onback={trail.length > 0 ? back : undefined}
		onselect={(id: string) => void goInto(id)}
		onaction={(next: PaneForm) => void open(next, true)}
		onadd={(next: AddForm) => {
			form = next;
		}}
		oncancel={() => {
			form = null;
		}}
		onclose={() => void select(null)}
		ondone={(result: Done) => void done(result)}
	/>
{:else}
	{@render idle?.()}
{/if}
