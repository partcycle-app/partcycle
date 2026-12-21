<!-- Entries of a bike's log, newest first: date, part, what happened. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import type { BikeLogEntry } from '#lib/part.js';

	let {
		entries,
		onselect
	}: {
		entries: BikeLogEntry[];
		/** Clicking a part selects it instead of opening its page (wide bike page). */
		onselect?: (id: string) => void;
	} = $props();

	function choose(event: MouseEvent, id: string): void {
		if (onselect === undefined || event.metaKey || event.ctrlKey || event.shiftKey) {
			return;
		}
		event.preventDefault();
		onselect(id);
	}
</script>

<ol class="rounded-lg border bg-card">
	{#each entries as entry (entry.id)}
		<li class="flex gap-3 border-b p-3 last:border-b-0">
			<time
				datetime={entry.at.toISOString()}
				class="w-24 flex-none pt-px font-mono text-small text-muted-foreground tabular-nums"
			>
				{entry.date}
			</time>
			<div class="min-w-0 flex-1">
				{#if entry.part.isBike}
					<p class="truncate font-semibold">Frame</p>
				{:else}
					<a
						href={resolve('/(app)/parts/[id]', { id: entry.part.id })}
						onclick={(e) => {
							choose(e, entry.part.id);
						}}
						class="block truncate font-semibold hover:underline"
					>
						{entry.part.name}
					</a>
				{/if}
				<p class="text-small text-muted-foreground">
					{entry.text}{#if entry.elsewhere !== null}
						<span
							class="ml-1.5 inline-block rounded-sm border px-1.5 font-mono text-label whitespace-nowrap"
						>
							{entry.elsewhere}
						</span>{/if}
				</p>
			</div>
		</li>
	{/each}
</ol>
