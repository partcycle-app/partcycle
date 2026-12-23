<!--
  Entries of a bike's log, newest first: what happened, to which part, when.
  Either one list (`entries`) or a list per month (`months`).
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import type { BikeLogEntry, LogMonth } from '#lib/part.js';

	let {
		entries = [],
		months,
		onselect
	}: {
		entries?: BikeLogEntry[];
		months?: LogMonth[];
		/** Clicking an entry selects its part instead of opening its page (wide bike page). */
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

{#snippet line(entry: BikeLogEntry)}
	<PartIcon type={entry.part.type} />
	<span class="min-w-0 flex-1">
		<span class="block font-medium">{entry.text}</span>
		<span class="block text-small text-muted-foreground">
			{[entry.part.isBike ? 'Frame' : entry.part.name, entry.elsewhere].filter(Boolean).join(', ')}
		</span>
	</span>
	<time datetime={entry.at.toISOString()} class="flex-none text-small text-muted-foreground">
		{entry.date}
	</time>
{/snippet}

{#snippet list(items: BikeLogEntry[])}
	<ol class="segments">
		{#each items as entry (entry.id)}
			<li class="flex overflow-hidden desktop:min-h-row-dense">
				{#if entry.part.isBike}
					<div class="flex flex-1 items-center gap-3.5 px-4 py-2.5">{@render line(entry)}</div>
				{:else}
					<a
						href={resolve('/(app)/parts/[id]', { id: entry.part.id })}
						onclick={(e) => {
							choose(e, entry.part.id);
						}}
						class="flex min-w-0 flex-1 items-center gap-3.5 px-4 py-2.5 -outline-offset-2 hover:bg-raised"
					>
						{@render line(entry)}
					</a>
				{/if}
			</li>
		{/each}
	</ol>
{/snippet}

{#if months === undefined}
	{@render list(entries)}
{:else}
	<div class="flex flex-col gap-4.5">
		{#each months as month (month.label)}
			<section class="flex flex-col gap-2">
				<h3 class="px-4 text-small font-medium text-muted-foreground">{month.label}</h3>
				{@render list(month.entries)}
			</section>
		{/each}
	</div>
{/if}
