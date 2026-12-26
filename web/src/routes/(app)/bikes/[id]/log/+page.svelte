<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import LogList from '#lib/components/bike/log-list.svelte';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import WideLog from '#lib/components/bike/wide-log.svelte';
	import { hiddenEntries } from '#lib/hidden.svelte.js';
	import { byMonth, logEntry } from '#lib/part.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	// More pages are appended in place; a new load (other bike) starts over.
	let more: typeof data.entries = $derived(data.entries.slice(0, 0));
	let next = $derived(data.next);
	let loading = $state(false);
	let failure = $state<string | null>(null);

	// Wide screens: a table of the entries and a pane with the selected one.
	const wide = new MediaQuery('min-width: 80rem');
	const entries = $derived([...data.entries, ...more]);

	const now = new Date();
	const months = $derived(
		byMonth(
			entries
				.filter((e) => !hiddenEntries.ids.includes(e.id))
				.map((e) => logEntry(e, data.bike.id, data.products, now))
		)
	);

	async function loadMore(): Promise<void> {
		if (next === null) {
			return;
		}
		loading = true;
		failure = null;
		try {
			const result = await api.GET('/v1/bikes/{id}/log', {
				params: { path: { id: data.bike.id }, query: { limit: 50, cursor: next } }
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				failure = problem.detail ?? problem.title;
				return;
			}
			more = [...more, ...result.data.items];
			next = result.data.next_cursor ?? null;
		} catch {
			failure = offline.detail ?? offline.title;
		} finally {
			loading = false;
		}
	}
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
			{entries}
			products={data.products}
			more={next === null ? null : () => void loadMore()}
			{loading}
			{failure}
			source={data.entries}
		/>
	{/key}
{:else if months.length === 0}
	<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">Nothing logged on this bike yet.</p>
{:else}
	<LogList {months} />
	{#if next !== null}
		<Button variant="tonal" onclick={() => void loadMore()} {loading}>Load more</Button>
	{/if}
	{#if failure !== null}
		<FormError message={failure} />
	{/if}
{/if}
