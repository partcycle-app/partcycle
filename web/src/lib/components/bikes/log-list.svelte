<!--
  Entries of a bike's log, newest first: what happened, to which part, when.
  A part's entry leads to the part, a service on the bike itself to its form.
  Either one list (`entries`) or a list per month (`months`).
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { PencilSimpleIcon } from 'phosphor-svelte';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { ServiceIcon } from '#lib/components/service-icon/index.js';
	import EditServiceSheet from '#lib/components/service/edit-service-sheet.svelte';
	import type { BikeLogEntry, LogMonth } from '#lib/parts/history.js';

	let {
		entries = [],
		months
	}: {
		entries?: BikeLogEntry[];
		months?: LogMonth[];
	} = $props();

	/** A service on the bike itself, being corrected. */
	let correcting = $state.raw<Pick<BikeLogEntry, 'service' | 'part'> | null>(null);

	const row = 'flex min-w-0 flex-1 items-center gap-3.5 px-4 py-2.5';
	const active = '-outline-offset-2 hover:bg-raised';
</script>

{#snippet line(entry: BikeLogEntry)}
	<ServiceIcon kind={entry.icon} />
	<span class="min-w-0 flex-1">
		<span class="block font-medium">{entry.text}</span>
		{#each entry.service?.details ?? [] as detail (detail)}
			<span class="block text-small text-muted-foreground">{detail}</span>
		{/each}
		<span class="flex items-center gap-1.5 text-small text-muted-foreground">
			<PartIcon type={entry.part.type} class="size-4" />
			<span class="min-w-0">
				{[entry.part.isBike ? 'Frame' : entry.part.name, entry.elsewhere]
					.filter(Boolean)
					.join(', ')}
			</span>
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
				{#if entry.part.isBike && entry.service !== null}
					<button
						type="button"
						class={[row, active, 'cursor-pointer text-left']}
						onclick={() => (correcting = entry)}
					>
						{@render line(entry)}
						<PencilSimpleIcon size={16} aria-label="Edit" class="flex-none text-muted-foreground" />
					</button>
				{:else if entry.part.isBike}
					<div class={row}>{@render line(entry)}</div>
				{:else}
					<a href={resolve('/(app)/parts/[id]', { id: entry.part.id })} class={[row, active]}>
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

{#if correcting?.service}
	<EditServiceSheet
		service={correcting.service}
		partName={correcting.part.name}
		onclose={() => (correcting = null)}
	/>
{/if}
