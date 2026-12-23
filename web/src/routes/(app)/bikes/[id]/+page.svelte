<script lang="ts">
	import { MediaQuery, SvelteSet } from 'svelte/reactivity';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { ArrowSquareOutIcon } from 'phosphor-svelte';
	import { findPart, partsOf, logPageSize, type TreeTarget } from '#lib/bike.js';
	import LogList from '#lib/components/bike/log-list.svelte';
	import LogPages from '#lib/components/bike/log-pages.svelte';
	import BikeDrawing from '#lib/components/bike/bike-drawing.svelte';
	import DueCard from '#lib/components/bike/due-card.svelte';
	import PartDetail from '#lib/components/bike/part-detail.svelte';
	import { delayed, LoadingBar } from '#lib/components/loading/index.js';
	import PartTree from '#lib/components/bike/part-tree.svelte';
	import { loadPartLists, loadPartView, type PartLists, type PartView } from '#lib/part-page.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const overview = $derived(data.overview);
	const units = $derived(data.user.unit_system);

	// Groups with a due or soon part start open; the user's toggles win after that.
	const open = $derived(new SvelteSet(overview.groups.filter((g) => g.open).map((g) => g.key)));

	// With the side menu there is room for the drawing next to the parts.
	const menu = new MediaQuery('min-width: 64rem');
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

	// Hover coupling: a row lights up its part in the drawing, a part its row.
	let hoveredRow = $state<TreeTarget | null>(null);
	let hoveredPart = $state<string | null>(null);
	const lit = $derived(
		new Set([
			...(selected === null ? [] : [selected]),
			...(hoveredPart === null ? [] : [hoveredPart]),
			...partsOf(overview.groups, hoveredRow)
		])
	);
	const hoveredInTree = $derived(
		hoveredPart === null ? null : findPart(overview.groups, hoveredPart)
	);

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
	const loading = $derived(selected !== null && !failed && view?.part.id !== selected);
	// Only the panel loads; the drawing and the parts stay as they are.
	const paneLoading = delayed(() => loading);
</script>

<svelte:head>
	<title>{data.bike.name}</title>
</svelte:head>

<!-- On wide screens the due card is in the panel; one per page is enough. -->
{#snippet first()}
	{#if overview.next?.task}
		<DueCard
			id={overview.next.id}
			type={overview.next.type}
			title={overview.next.task.title}
			why={overview.next.value}
			action={overview.next.task.action}
		/>
	{/if}
{/snippet}

<div
	class="lg:grid lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)] lg:items-start lg:gap-6 xl:grid-cols-[minmax(0,1.15fr)_minmax(17rem,1fr)_minmax(20rem,1.05fr)]"
>
	{#if menu.current}
		<div class="flex flex-col gap-6 lg:sticky lg:top-6 xl:static">
			<BikeDrawing
				drawing={data.bike.bike_type ?? 'gravel'}
				parts={overview.drawn}
				lit={wide.current ? lit : undefined}
				onhover={(id: string | null) => {
					hoveredPart = id;
				}}
				onselect={wide.current ? (id: string) => void select(id) : undefined}
			/>

			{#if wide.current && data.latest.length > 0}
				<!-- Wide screens: the whole log, a page at a time. It replaces the Log tab. -->
				<section aria-labelledby="log" class="flex flex-col gap-1.5">
					<h2 id="log" class="px-4 text-small font-medium text-muted-foreground">Log</h2>
					<LogPages
						bikeId={data.bike.id}
						first={data.latest}
						next={data.logNext}
						size={logPageSize}
						onselect={(id: string) => void select(id)}
					/>
				</section>
			{:else if data.latest.length > 0}
				<section aria-labelledby="latest" class="flex flex-col gap-2">
					<div class="flex items-center justify-between px-4 text-small">
						<h2 id="latest" class="font-medium text-muted-foreground">Latest</h2>
						<a
							href={resolve('/(app)/bikes/[id]/log', { id: data.bike.id })}
							class="font-medium hover:underline"
						>
							Full log
						</a>
					</div>
					<LogList entries={data.latest.slice(0, 5)} />
				</section>
			{/if}
		</div>
	{/if}

	<section aria-label="Parts">
		{#if overview.groups.length === 0}
			<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">No parts on this bike yet.</p>
		{:else if wide.current}
			<PartTree
				groups={overview.groups}
				{open}
				{selected}
				hovered={hoveredInTree}
				onselect={(id: string) => void select(id)}
				onhover={(target: TreeTarget | null) => {
					hoveredRow = target;
				}}
			/>
		{:else}
			<PartTree groups={overview.groups} {first} {open} />
		{/if}
	</section>

	{#if wide.current && selected !== null}
		<aside
			aria-labelledby="detail-title"
			aria-busy={loading}
			class="relative order-3 flex max-h-[calc(100dvh-3rem)] min-h-row flex-col gap-4 overflow-y-auto rounded-xl bg-panel p-6 xl:sticky xl:top-6"
		>
			{#if paneLoading.current}
				<LoadingBar class="absolute inset-x-0 top-0" />
			{/if}
			{#if failed}
				<p class="text-destructive">Couldn't load this part. Reload to try again.</p>
			{:else if view !== null}
				<div class="flex flex-col gap-4">
					<PartDetail
						{view}
						{units}
						now={new Date()}
						panel
						onselect={(id: string) => void select(id)}
					/>
					<a
						href={resolve('/(app)/parts/[id]', { id: view.part.id })}
						class="flex min-h-11 items-center gap-1.5 self-start text-small font-medium hover:underline"
					>
						<ArrowSquareOutIcon size={18} aria-hidden="true" />Open part page
					</a>
				</div>
			{/if}
		</aside>
	{/if}
</div>
