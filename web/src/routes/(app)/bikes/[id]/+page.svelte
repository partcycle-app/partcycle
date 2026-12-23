<script lang="ts">
	import { tick } from 'svelte';
	import { MediaQuery, SvelteSet } from 'svelte/reactivity';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { ArrowSquareOutIcon } from 'phosphor-svelte';
	import {
		findPart,
		markersOf,
		targetOf,
		logPageSize,
		type GroupKey,
		type Marker,
		type TreeTarget
	} from '#lib/bike.js';
	import LogList from '#lib/components/bike/log-list.svelte';
	import LogPages from '#lib/components/bike/log-pages.svelte';
	import BikeDrawing from '#lib/components/bike/bike-drawing.svelte';
	import PartDetail from '#lib/components/bike/part-detail.svelte';
	import PartTree from '#lib/components/bike/part-tree.svelte';
	import { loadPartLists, loadPartView, type PartLists, type PartView } from '#lib/part-page.js';
	import { cn } from '#lib/utils.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const overview = $derived(data.overview);
	const units = $derived(data.user.unit_system);

	// Groups with a due or soon part start open; the user's toggles win after that.
	const open = $derived(new SvelteSet(overview.groups.filter((g) => g.open).map((g) => g.key)));
	let highlight = $state<GroupKey | null>(null);

	async function showGroup(key: GroupKey): Promise<void> {
		open.add(key);
		highlight = key;
		await tick();
		document.getElementById(`group-${key}`)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
	}

	// Wide screens: parts tree, drawing and the selected part side by side.
	// A click selects; nothing navigates away from the bike.
	const wide = new MediaQuery('min-width: 80rem');

	/** The most urgent part opens the panel when nothing is chosen yet. */
	const firstPart = $derived(
		overview.groups.flatMap((g) => g.rows).find((r) => !r.isBike)?.id ?? null
	);
	// Shallow routing keeps `page.url` as it was; the choice lives in `page.state`.
	const requested = $derived(page.state.part ?? page.url.searchParams.get('part'));
	const selected = $derived(
		requested !== null && findPart(overview.groups, requested) !== null ? requested : firstPart
	);

	async function select(id: string): Promise<void> {
		const target = findPart(overview.groups, id);
		if (target !== null) {
			open.add(target.group);
		}
		// In the URL, so reload and a shared link keep the part.
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- the path is resolve()d
		await goto(resolve('/(app)/bikes/[id]', { id: data.bike.id }) + `?part=${id}`, {
			shallow: true,
			replace: true,
			state: { part: id }
		});
	}

	function selectMarker(marker: Marker): void {
		if ('part' in marker.target) {
			void select(marker.target.part);
			return;
		}
		// A wheel: its most urgent part, and the group opens in the tree.
		const key = marker.target.group;
		const first = overview.groups.find((g) => g.key === key)?.rows[0];
		void showGroup(key);
		if (first !== undefined) {
			void select(first.id);
		}
	}

	// Hover coupling: a row lights up its marker, a marker its row.
	let hoveredRow = $state<TreeTarget | null>(null);
	let hoveredMarker = $state<Marker | null>(null);
	const lit = $derived(
		markersOf(
			overview,
			hoveredRow ?? (selected === null ? null : findPart(overview.groups, selected))
		)
	);
	const hoveredInTree = $derived(hoveredMarker === null ? null : targetOf(overview, hoveredMarker));

	// The panel's part, loaded when the selection changes. The lists are the
	// same for every part, so they load once.
	let lists: Promise<PartLists> | null = null;
	let view = $state<PartView | null>(null);
	let failed = $state(false);
	$effect(() => {
		const id = selected;
		if (!wide.current || id === null) {
			return;
		}
		lists ??= loadPartLists(fetch);
		let current = true;
		failed = false;
		loadPartView(fetch, id, units, lists, new Date()).then(
			(loaded) => {
				if (current) {
					view = loaded;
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
	const loading = $derived(view !== null && view.part.id !== selected);
</script>

<svelte:head>
	<title>{data.bike.name}</title>
</svelte:head>

<div
	class="flex flex-col gap-3.5 lg:grid lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)] lg:items-start lg:gap-6 xl:grid-cols-[minmax(0,1.15fr)_minmax(17rem,1fr)_minmax(20rem,1.05fr)]"
>
	<div class="flex flex-col gap-6 lg:sticky lg:top-6 xl:static">
		<div class="rounded-lg border bg-card px-2 pt-3.5 pb-1.5 lg:px-4 lg:py-6">
			<!-- Bikes without a type yet get the gravel outline. -->
			<BikeDrawing
				drawing={data.bike.bike_type ?? 'gravel'}
				name={data.bike.name}
				markers={overview.markers}
				onGroup={(key: GroupKey) => void showGroup(key)}
				active={wide.current ? lit : undefined}
				onhover={wide.current
					? (marker: Marker | null) => {
							hoveredMarker = marker;
						}
					: undefined}
				onselect={wide.current ? selectMarker : undefined}
			/>
		</div>

		{#if wide.current && data.latest.length > 0}
			<!-- Wide screens: the whole log, a page at a time. It replaces the Log tab. -->
			<section aria-labelledby="log" class="flex flex-col gap-1.5">
				<h2
					id="log"
					class="font-mono text-label font-medium tracking-[0.08em] text-muted-foreground uppercase"
				>
					Log
				</h2>
				<LogPages
					bikeId={data.bike.id}
					first={data.latest}
					next={data.logNext}
					size={logPageSize}
					onselect={(id: string) => void select(id)}
				/>
			</section>
		{:else if data.latest.length > 0}
			<!-- Desktop only: on phones the Log tab holds it. -->
			<section aria-labelledby="latest" class="hidden flex-col gap-1.5 lg:flex">
				<div class="flex items-center justify-between">
					<h2
						id="latest"
						class="font-mono text-label font-medium tracking-[0.08em] text-muted-foreground uppercase"
					>
						Latest
					</h2>
					<a
						href={resolve('/(app)/bikes/[id]/log', { id: data.bike.id })}
						class="text-small text-link hover:underline"
					>
						Full log
					</a>
				</div>
				<LogList entries={data.latest.slice(0, 5)} />
			</section>
		{/if}
	</div>

	<section aria-labelledby="parts" class="flex flex-col">
		<h2
			id="parts"
			class="mt-1.5 mb-1 font-mono text-label font-medium tracking-[0.08em] text-muted-foreground uppercase"
		>
			Parts · {overview.parts}
		</h2>
		{#if overview.groups.length === 0}
			<div class="rounded-lg border border-dashed p-6 text-center text-muted-foreground">
				No parts on this bike yet.
			</div>
		{:else if wide.current}
			<PartTree
				groups={overview.groups}
				{open}
				{highlight}
				{selected}
				hovered={hoveredInTree}
				onselect={(id: string) => void select(id)}
				onhover={(target: TreeTarget | null) => {
					hoveredRow = target;
				}}
			/>
		{:else}
			<PartTree groups={overview.groups} {open} {highlight} />
		{/if}
	</section>

	{#if wide.current && selected !== null}
		<aside
			aria-labelledby="detail-title"
			aria-busy={loading || view === null}
			class="order-3 flex max-h-[calc(100dvh-3rem)] flex-col gap-4 overflow-y-auto border-l pl-6 xl:sticky xl:top-6"
		>
			{#if failed}
				<p class="text-destructive">Couldn't load this part. Reload to try again.</p>
			{:else if view === null}
				<p class="text-muted-foreground">Loading…</p>
			{:else}
				<div class={cn('flex flex-col gap-4 transition-opacity', loading && 'opacity-60')}>
					<PartDetail
						{view}
						{units}
						now={new Date()}
						panel
						onselect={(id: string) => void select(id)}
					/>
					<a
						href={resolve('/(app)/parts/[id]', { id: view.part.id })}
						class="flex min-h-11 items-center gap-1.5 self-start text-link hover:underline"
					>
						<ArrowSquareOutIcon size={18} aria-hidden="true" />Open part page
					</a>
				</div>
			{/if}
		</aside>
	{/if}
</div>
