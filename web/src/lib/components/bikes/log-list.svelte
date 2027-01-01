<!--
  Entries of a bike's log, newest first: what happened, to which part, when.
  A part's entry leads to the part, a service on the bike itself to its form.
  Either one list (`entries`) or a list per month (`months`).
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { ServiceIcon } from '#lib/components/service-icon/index.js';
	import EditServiceSheet from '#lib/components/service/edit-service-sheet.svelte';
	import ListRow from '#lib/components/ui/list-row.svelte';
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
</script>

{#snippet list(items: BikeLogEntry[])}
	<ol class="segments">
		{#each items as entry (entry.id)}
			<ListRow
				title={entry.measured === null ? entry.text : 'Measured'}
				aside={entry.date}
				at={entry.at}
				details={entry.measured === null ? entry.service?.details : [entry.measured]}
				href={entry.part.isBike ? undefined : resolve('/(app)/parts/[id]', { id: entry.part.id })}
				onedit={entry.part.isBike && entry.service !== null
					? () => {
							correcting = entry;
						}
					: undefined}
			>
				{#snippet icon()}
					<ServiceIcon kind={entry.icon} class="size-6 desktop:size-5" />
				{/snippet}
				{#snippet below()}
					<span class="mt-0.5 flex items-center gap-1.5 text-small text-muted-foreground">
						<PartIcon type={entry.part.type} class="size-4" />
						<span class="min-w-0">
							{[entry.part.isBike ? 'Frame' : entry.part.name, entry.elsewhere]
								.filter(Boolean)
								.join(', ')}
						</span>
					</span>
				{/snippet}
			</ListRow>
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
