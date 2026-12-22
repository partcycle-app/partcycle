<!--
  The whole log of a bike, a page at a time, under a heading per month.
  The API pages with cursors, so it goes back and forth (Newer / Older)
  rather than jumping to a page number.
-->
<script lang="ts">
	import { CaretLeftIcon, CaretRightIcon } from 'phosphor-svelte';
	import { api } from '#lib/api/client.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { byMonth, logEntry, type BikeLogEntry } from '#lib/part.js';
	import { cn } from '#lib/utils.js';
	import LogList from './log-list.svelte';

	let {
		bikeId,
		first,
		next,
		size,
		onselect
	}: {
		bikeId: string;
		/** The first page, loaded with the bike. */
		first: BikeLogEntry[];
		/** Cursor of the second page, `null` if the first is all there is. */
		next: string | null;
		/** Entries per page. */
		size: number;
		onselect?: (id: string) => void;
	} = $props();

	// cursors[i] loads page i; the first page came with the bike.
	const cursors = $state<(string | null)[]>([null]);
	let index = $state(0);
	let loaded = $state<{ entries: BikeLogEntry[]; next: string | null } | null>(null);
	let busy = $state(false);
	let failed = $state(false);

	const entries = $derived(index === 0 || loaded === null ? first : loaded.entries);
	const older = $derived(index === 0 || loaded === null ? next : loaded.next);
	const months = $derived(byMonth(entries));
	const start = $derived(index * size + 1);

	async function go(to: number): Promise<void> {
		if (to === 0) {
			index = 0;
			loaded = null;
			return;
		}
		const cursor = to === cursors.length ? older : cursors[to];
		if (cursor === null || cursor === undefined) {
			return;
		}
		busy = true;
		failed = false;
		const result = await api.GET('/v1/bikes/{id}/log', {
			params: { path: { id: bikeId }, query: { limit: size, cursor } }
		});
		busy = false;
		if (result.data === undefined) {
			failed = true;
			return;
		}
		const now = new Date();
		if (to === cursors.length) {
			cursors.push(cursor);
		}
		index = to;
		loaded = {
			entries: result.data.items.map((e) => logEntry(e, bikeId, now)),
			next: result.data.next_cursor ?? null
		};
	}
</script>

<div class={cn('flex flex-col gap-2 transition-opacity', busy && 'opacity-60')} aria-busy={busy}>
	<LogList {months} {onselect} />
	{#if failed}
		<p class="text-small text-destructive">Couldn't load more entries. Try again.</p>
	{/if}
	{#if index > 0 || older !== null}
		<nav aria-label="Log pages" class="flex items-center justify-between gap-3">
			<Button
				variant="outline"
				class="px-3"
				disabled={index === 0 || busy}
				onclick={() => void go(index - 1)}
			>
				<CaretLeftIcon aria-hidden="true" />Newer
			</Button>
			<p class="font-mono text-small text-muted-foreground tabular-nums">
				{start}–{start + entries.length - 1}
			</p>
			<Button
				variant="outline"
				class="px-3"
				disabled={older === null || busy}
				onclick={() => void go(index + 1)}
			>
				Older<CaretRightIcon aria-hidden="true" />
			</Button>
		</nav>
	{/if}
</div>
