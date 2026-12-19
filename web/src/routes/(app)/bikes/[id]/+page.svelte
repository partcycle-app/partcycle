<script lang="ts">
	import { tick } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import type { GroupKey } from '#lib/bike.js';
	import { resolve } from '$app/paths';
	import LogList from '#lib/components/bike/log-list.svelte';
	import BikeDrawing from '#lib/components/bike/bike-drawing.svelte';
	import PartTree from '#lib/components/bike/part-tree.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const overview = $derived(data.overview);

	// Groups with a due or soon part start open; the user's toggles win after that.
	const open = $derived(new SvelteSet(overview.groups.filter((g) => g.open).map((g) => g.key)));
	let highlight = $state<GroupKey | null>(null);

	async function showGroup(key: GroupKey): Promise<void> {
		open.add(key);
		highlight = key;
		await tick();
		document.getElementById(`group-${key}`)?.scrollIntoView({ behavior: 'smooth', block: 'start' });
	}
</script>

<svelte:head>
	<title>{data.bike.name}</title>
</svelte:head>

<div
	class="flex flex-col gap-3.5 lg:grid lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)] lg:items-start lg:gap-6"
>
	<div class="flex flex-col gap-6 lg:sticky lg:top-6">
		<div class="rounded-lg border bg-card px-2 pt-3.5 pb-1.5 lg:px-4 lg:py-6">
			<!-- Bikes without a type yet get the gravel outline. -->
			<BikeDrawing
				drawing={data.bike.bike_type ?? 'gravel'}
				name={data.bike.name}
				markers={overview.markers}
				onGroup={(key: GroupKey) => void showGroup(key)}
			/>
		</div>

		{#if data.latest.length > 0}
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
				<LogList entries={data.latest} />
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
		{:else}
			<PartTree groups={overview.groups} {open} {highlight} />
		{/if}
	</section>
</div>
