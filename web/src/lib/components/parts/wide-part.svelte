<!--
  Part page on a wide screen: the bike with the part lit, four figures, wear
  over the distance ridden for parts that are measured, what hangs on it, and
  its history. What can be done is in the pane, forms open there.
-->
<script lang="ts">
	import { afterNavigate, goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { BellIcon, CaretLeftIcon, PencilSimpleIcon, TrashIcon } from 'phosphor-svelte';
	import { ComingSoonMenu } from '#lib/components/coming-soon/index.js';
	import { showDone } from '#lib/components/service/done.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { backOnClick, goBack } from '#lib/shared/way-back.js';
	import { hasModifier, isCovered, isTaken } from '#lib/shared/keys.js';
	import { formOf, type AddForm, type PaneForm, type PartAction } from '#lib/parts/part-action.js';
	import { historyRows, partFigures } from '#lib/parts/part-life.js';
	import { sharedPartLists, type PartPage } from '#lib/parts/part-page.js';
	import { partNote } from '#lib/parts/part.js';
	import type { Done } from '#lib/shared/undo.js';
	import { wearCurve } from '#lib/parts/wear-curve.js';
	import BikeDrawing from '#lib/components/parts/drawing/bike-drawing.svelte';
	import FigureTiles from '#lib/components/parts/drawing/figure-tiles.svelte';
	import PartHistory from './part-history.svelte';
	import PartPane from './part-pane.svelte';
	import PartRow from './part-row.svelte';
	import WearCurve from './wear-curve.svelte';

	let {
		view,
		units,
		back
	}: {
		view: PartPage;
		units: UnitSystem;
		/** The page above, for a part that was opened directly. */
		back: { href: string };
	} = $props();

	const now = new Date();
	const part = $derived(view.part);
	const retired = $derived(part.retired_at !== null);
	const mounted = $derived(part.mount !== null);
	const figures = $derived(partFigures(view, view.life, units, now));
	const curve = $derived(wearCurve(view, view.life, units));
	const rows = $derived(historyRows(view.history, view.life));
	const measureHref = $derived(
		part.serviceable && !retired
			? `${resolve('/(app)/parts/[id]/[action=action]', { id: part.id, action: 'service' })}?kind=measure`
			: null
	);

	const lists = sharedPartLists();
	let form = $state.raw<PaneForm | AddForm | null>(null);

	// A form by its address opens in the pane.
	afterNavigate(({ to }) => {
		const asked = to === null ? null : formOf(to.url.searchParams, part.id);
		if (asked === null) {
			return;
		}
		form = asked;
		// Off the address again, or a reload would bring back a form that was closed.
		void goto(resolve('/(app)/parts/[id]', { id: part.id }), { shallow: true, replace: true });
	});

	function open(action: PartAction, kind: string | null = null): void {
		form = { id: part.id, action, kind };
	}

	async function done(result: Done): Promise<void> {
		showDone(result);
		if (result.gone === true) {
			await goBack(back.href, resolve('/(app)/parts/[id]', { id: part.id }));
			return;
		}
		await refreshAll();
		form = null;
	}

	function onkeydown(event: KeyboardEvent): void {
		if (form !== null) {
			if (event.key === 'Escape' && !event.defaultPrevented && !isCovered()) {
				form = null;
			}
			return;
		}
		if (isTaken(event) || hasModifier(event) || retired) {
			return;
		}
		const key = event.key.toLowerCase();
		const action: PartAction | null =
			key === 'l' && part.serviceable
				? 'service'
				: key === 's' && mounted
					? 'swap'
					: key === 'm' && !mounted
						? 'mount'
						: null;
		if (action !== null) {
			event.preventDefault();
			open(action);
		}
	}
</script>

<svelte:window {onkeydown} />

<main
	class="flex flex-col gap-5 px-7 pt-5 pb-6 has-data-pane:pr-93 2xl:has-data-pane:pr-105 desktop:text-small"
>
	<header class="flex min-h-12 items-center gap-1">
		<!-- eslint-disable svelte/no-navigation-without-resolve -- the page resolve()s it -->
		<Button
			href={back.href}
			onclick={backOnClick(back.href)}
			variant="ghost"
			size="icon"
			aria-label="Back"
			class="-ml-2 flex-none"
		>
			<CaretLeftIcon aria-hidden="true" class="size-5" />
		</Button>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
		<h1
			class="max-w-1/2 flex-none truncate text-heading leading-tight font-semibold tracking-tight"
			title={part.name}
		>
			{part.name}
		</h1>
		<p class="ml-3 min-w-0 flex-1 truncate text-muted-foreground">
			{partNote(part, view.bike, now, false)}
		</p>
		<Button
			href={resolve('/(app)/parts/[id]/[action=action]', { id: part.id, action: 'edit' })}
			onclick={(event: MouseEvent) => {
				event.preventDefault();
				open('edit');
			}}
			variant="tonal"
			class="mr-2 flex-none"
		>
			<PencilSimpleIcon aria-hidden="true" />Edit part
		</Button>
		<ComingSoonMenu label={part.name} items={[{ icon: BellIcon, label: 'Edit reminders' }]}>
			<DropdownMenu.Item
				onSelect={() => {
					open('delete');
				}}
			>
				<TrashIcon aria-hidden="true" />Delete part
			</DropdownMenu.Item>
		</ComingSoonMenu>
	</header>

	<div class="flex items-center gap-6 2xl:gap-8">
		{#if view.bike !== null}
			<div class="w-60 flex-none 2xl:w-88">
				<BikeDrawing
					drawing={view.bike.type ?? 'gravel'}
					parts={view.drawn}
					lit={new Set([part.id])}
				/>
			</div>
		{/if}
		<FigureTiles {figures} row={view.bike === null} />
	</div>

	{#if curve !== null}
		<WearCurve
			{curve}
			{units}
			href={measureHref}
			onmeasure={() => {
				open('service', 'measure');
			}}
		/>
	{/if}

	{#if view.children.length > 0}
		<section aria-labelledby="parts-on-it" class="flex flex-col gap-2">
			<h2 id="parts-on-it" class="px-2.5 text-lead font-semibold">Parts on it</h2>
			<ul class="segments">
				{#each view.children as child (child.id)}
					<PartRow
						icon
						row={child}
						depth={child.depth}
						onremind={(id: string) => {
							form = { id, action: 'remind', kind: null };
						}}
					/>
				{/each}
			</ul>
		</section>
	{/if}

	<PartHistory {rows} partName={part.name} {units} />

	<PartPane
		selected={part.id}
		own={view}
		{form}
		lists={() => lists(view)}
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
		onclose={() => {
			form = null;
		}}
		ondone={(result: Done) => void done(result)}
	/>
</main>
