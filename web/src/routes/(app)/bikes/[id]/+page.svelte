<script lang="ts">
	import { besideMenu } from '#lib/shared/wide.js';
	import { untrack } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import BikeDrawing from '#lib/components/parts/drawing/bike-drawing.svelte';
	import DueCard from '#lib/components/bikes/due-card.svelte';
	import LogList from '#lib/components/bikes/log-list.svelte';
	import NoParts from '#lib/components/bikes/no-parts.svelte';
	import PartTree from '#lib/components/bikes/part-tree.svelte';
	import { wideParts } from '#lib/components/bikes/lazy.js';
	import type { GroupKey } from '#lib/parts/labels.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	wideParts.follow();
	const WideParts = $derived(wideParts.current);

	const overview = $derived(data.overview);

	const bikeId = $derived(data.bike.id);
	// Groups with a due or soon part start open; the user's toggles win after
	// that, also when a change on the page loads the bike again.
	const start = $derived({
		bikeId,
		open: untrack(() => new SvelteSet(overview.groups.filter((g) => g.open).map((g) => g.key)))
	});
	const open = $derived(start.open);

	// Back from a part or its form, the same groups are open.
	snapshot<GroupKey[]>({
		capture: () => [...open],
		restore: (keys) => {
			open.clear();
			for (const key of keys) {
				open.add(key);
			}
		}
	});
</script>

<svelte:head>
	<title>{data.bike.name}</title>
</svelte:head>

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

{#if WideParts !== null}
	<!-- Another bike starts over: its own sorting, selection and form. -->
	{#key data.bike.id}
		<WideParts
			bike={data.bike}
			{overview}
			units={data.user.unit_system}
			lastRide={data.lastRide}
			lastService={data.lastService}
		/>
	{/key}
{:else}
	<div class="lg:grid lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)] lg:items-start lg:gap-6">
		{#if besideMenu.current}
			<div class="flex flex-col gap-6 lg:sticky lg:top-6">
				<BikeDrawing drawing={data.bike.bike_type ?? 'gravel'} parts={overview.drawn} />

				{#if data.latest.length > 0}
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
						<LogList entries={data.latest} />
					</section>
				{/if}
			</div>
		{/if}

		<section aria-label="Parts" class="flex flex-col gap-3">
			{#if overview.parts === 0}
				<NoParts bike={data.bike} />
			{/if}
			{#if overview.groups.length > 0}
				<PartTree groups={overview.groups} {first} {open} />
			{/if}
		</section>
	</div>
{/if}
