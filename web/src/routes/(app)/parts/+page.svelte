<!--
  All parts, by where they are: in stock, on a bike, or retired. A list that
  leads to the part on phones, the table with the pane on wide screens.
-->
<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { afterNavigate, goto, snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { MagnifyingGlassIcon, PlusIcon } from 'phosphor-svelte';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import PartSearch from '#lib/components/parts/part-search.svelte';
	import SetUpButton from '#lib/components/service/set-up-button.svelte';
	import PartsWithPane from '#lib/components/parts/parts-with-pane.svelte';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import Segmented from '#lib/components/ui/segmented.svelte';
	import { RemainingValue } from '#lib/components/status/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatDistance } from '#lib/shared/format.js';
	import { addFormOf, type AddForm } from '#lib/parts/part-action.js';
	import { places, type Place } from '#lib/parts/stock.js';
	import { searchGroups, type SortKey } from '#lib/parts/table.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const wide = new MediaQuery('min-width: 80rem');
	const units = $derived(data.user.unit_system);

	const holds = (place: Place, id: string): boolean =>
		data.stock[place].some((group) => group.rows.some((row) => row.id === id));

	const requested = $derived(page.state.part ?? page.url.searchParams.get('part'));
	let chosen = $state<Place | null>(null);
	/** Until one is chosen: where the part from the address is. */
	const place = $derived(
		chosen ??
			(requested ? places.find((candidate) => holds(candidate, requested)) : undefined) ??
			'stock'
	);
	const groups = $derived(data.stock[place]);
	const selected = $derived(requested && holds(place, requested) ? requested : null);

	let table: { add: () => void; fill: (form: AddForm) => void } | undefined = $state();

	// "Add part" by its address: the form opens in the pane.
	afterNavigate(({ to }) => {
		const form = to === null ? null : addFormOf(to.url.searchParams);
		if (form === null) {
			return;
		}
		table?.fill(form);
		// Off the address again, or a reload would ask for one more part.
		void goto(resolve('/(app)/parts'), { shallow: true, replace: true, state: { part: '' } });
	});

	let query = $state('');
	let searching = $state(false);
	const found = $derived(searchGroups(groups, query));

	// Back from a part, the list is as it was.
	snapshot<{ chosen: Place | null; query: string }>({
		capture: () => ({ chosen, query }),
		restore: (value) => {
			chosen = value.chosen;
			query = value.query;
			searching = value.query !== '';
		}
	});

	const options = [
		{ value: 'stock' as const, label: 'In stock' },
		{ value: 'mounted' as const, label: 'Mounted' },
		{ value: 'retired' as const, label: 'Retired' }
	];
	const columns: Record<Place, SortKey[]> = {
		stock: ['name', 'type', 'next', 'left', 'ridden'],
		mounted: ['name', 'bike', 'type', 'next', 'left', 'ridden'],
		retired: ['name', 'type', 'ridden']
	};
	const empty: Record<Place, string> = {
		stock: 'Nothing in stock. Parts you add or unmount wait here for their next turn.',
		mounted: 'No parts on your bikes yet.',
		retired: 'No retired parts. They keep their history here.'
	};
</script>

<svelte:head>
	<title>Parts</title>
</svelte:head>

{#snippet filter()}
	<Segmented label="Parts" {options} bind:value={() => place, (value) => (chosen = value)} />
{/snippet}

{#if wide.current}
	<main
		class="flex flex-col gap-5 px-7 pt-5 pb-6 has-data-pane:pr-93 2xl:has-data-pane:pr-105 desktop:text-small"
	>
		<header class="flex min-h-12 items-center gap-5">
			<h1 class="text-heading leading-tight font-semibold tracking-tight">Parts</h1>
			<div class="shrink-0">{@render filter()}</div>
			<div class="ml-auto w-60 min-w-0"><PartSearch bind:value={query} /></div>
			<Button variant="tonal" onclick={() => table?.add()}>
				<PlusIcon aria-hidden="true" />Add part
			</Button>
		</header>
		<section aria-label="Parts">
			{#if groups.length === 0}
				<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">{empty[place]}</p>
			{/if}
			<PartsWithPane
				bind:this={table}
				{groups}
				columns={columns[place]}
				{query}
				{units}
				source={data.stock}
				href={resolve('/(app)/parts')}
				{selected}
			/>
		</section>
	</main>
{:else}
	<main class="mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7 pb-6">
		<PageHeader title="Parts">
			{#snippet actions()}
				<Button
					variant="ghost"
					size="icon"
					aria-label="Search"
					aria-expanded={searching}
					onclick={() => {
						searching = !searching;
						query = '';
					}}
				>
					<MagnifyingGlassIcon aria-hidden="true" class="size-6" />
				</Button>
				<Button
					href={resolve('/(app)/parts/new')}
					variant="ghost"
					size="icon"
					aria-label="Add part"
					class="-mr-2"
				>
					<PlusIcon aria-hidden="true" class="size-6" />
				</Button>
			{/snippet}
		</PageHeader>
		{#if searching}
			<PartSearch bind:value={query} autofocus={query === ''} />
		{/if}
		{@render filter()}

		{#if groups.length === 0}
			<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">{empty[place]}</p>
		{:else if found.length === 0}
			<p role="status" class="rounded-xl bg-card px-4 py-5 text-muted-foreground">
				No part matches “{query}”.
			</p>
		{/if}
		{#each found as group (group.key)}
			<section aria-labelledby={`parts-${group.key}`}>
				<h2
					id={`parts-${group.key}`}
					class="px-4 pt-1.5 pb-2 text-small font-medium text-muted-foreground"
				>
					{group.label}
				</h2>
				<ul class="segments">
					{#each group.rows as row (row.id)}
						<li class="flex overflow-hidden">
							<a
								href={resolve('/(app)/parts/[id]', { id: row.id })}
								class="flex min-w-0 flex-1 items-center gap-3.5 px-4 py-2.5 -outline-offset-2 hover:bg-raised"
							>
								<PartIcon type={row.type} />
								<span class="min-w-0 flex-1">
									<span class="line-clamp-2 leading-snug font-medium wrap-anywhere">
										{row.name}
									</span>
									<span class="block text-small text-muted-foreground">{row.about}</span>
									{#if row.suggested.length > 0}
										<span class="block text-small text-muted-foreground">
											{row.distance === 0 ? 'New' : formatDistance(row.distance, units)}, no
											reminder
										</span>
									{/if}
								</span>
								{#if row.suggested.length > 0}
									<!-- The button beside the link takes this place. -->
								{:else if row.status === 'ok'}
									<span class="flex-none text-right">
										<span class="block font-semibold">{row.ridden}</span>
										{#if row.next !== null}
											<span class="block text-small text-muted-foreground">
												{row.next}: {row.value}
											</span>
										{/if}
									</span>
								{:else}
									<RemainingValue status={row.status} value={row.value} left={row.left} />
								{/if}
							</a>
							{#if row.suggested.length > 0}
								<SetUpButton
									id={row.id}
									templates={row.suggested}
									label={`Set up reminders for ${row.name}`}
									{units}
									class="mr-1 flex-none self-center"
								/>
							{/if}
						</li>
					{/each}
				</ul>
			</section>
		{/each}
	</main>
{/if}
