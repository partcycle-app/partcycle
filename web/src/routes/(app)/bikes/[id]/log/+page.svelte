<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { api } from '#lib/api/client.js';
	import LogList from '#lib/components/bikes/log-list.svelte';
	import ListEnd from '#lib/components/ui/list-end.svelte';
	import WideLog from '#lib/components/bikes/wide-log.svelte';
	import { hiddenEntries } from '#lib/shared/hidden.svelte.js';
	import { PagedList } from '#lib/shared/paged-list.svelte.js';
	import { byMonth, logEntry } from '#lib/parts/history.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const list = new PagedList<(typeof data.entries)[number]>({
		about: () => data.bike.id,
		first: () => ({ items: data.entries, next: data.next }),
		source: () => data.entries,
		get: (query) => api.GET('/v1/bikes/{id}/log', { params: { path: { id: data.bike.id }, query } })
	});

	// Wide screens: a table of the entries and a pane with the selected one.
	const wide = new MediaQuery('min-width: 80rem');

	const now = new Date();
	const months = $derived(
		byMonth(
			list.items
				.filter((e) => !hiddenEntries.ids.includes(e.id))
				.map((e) => logEntry(e, data.bike.id, data.products, now))
		)
	);
</script>

<svelte:head>
	<title>{data.bike.name} · Log</title>
</svelte:head>

{#if wide.current}
	<!-- Another bike starts over: its own filter and selection. -->
	{#key data.bike.id}
		<WideLog
			bike={data.bike}
			overview={data.overview}
			units={data.user.unit_system}
			entries={list.items}
			products={data.products}
			{list}
			source={data.entries}
		/>
	{/key}
{:else if months.length === 0}
	<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">Nothing logged on this bike yet.</p>
{:else}
	<LogList {months} />
	<ListEnd {list} />
{/if}
