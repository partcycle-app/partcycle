<!-- The history of a part on its wide page: what happened, where, and how far it had been ridden. -->
<script lang="ts">
	import { PencilSimpleIcon, TrashIcon } from 'phosphor-svelte';
	import { ServiceIcon } from '#lib/components/service-icon/index.js';
	import EditServiceSheet from '#lib/components/service/edit-service-sheet.svelte';
	import Segmented from '#lib/components/ui/segmented.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatDistance, type UnitSystem } from '#lib/shared/format.js';
	import { hiddenEntries } from '#lib/shared/hidden.svelte.js';
	import type { HistoryFilter, HistoryRow } from '#lib/parts/part-life.js';
	import type { LoggedService } from '#lib/service/texts.js';
	import { removeEntry } from '#lib/service/remove-entry.js';
	import { cn } from '#lib/utils.js';

	let {
		rows,
		partName,
		units
	}: {
		/** Newest first. */
		rows: HistoryRow[];
		partName: string;
		units: UnitSystem;
	} = $props();

	let filter = $state<HistoryFilter>('all');
	const kept = $derived(rows.filter((row) => !hiddenEntries.ids.includes(row.recordId)));
	const shown = $derived(kept.filter((row) => filter === 'all' || row.kind === filter));

	/** Without a single note the other columns share the whole width. */
	const noted = $derived(shown.some((row) => row.note !== ''));

	let correcting = $state.raw<LoggedService | null>(null);

	const filters: { value: HistoryFilter; label: string }[] = [
		{ value: 'all', label: 'All' },
		{ value: 'service', label: 'Services' },
		{ value: 'measurement', label: 'Measurements' },
		{ value: 'mount', label: 'Mounted' }
	];

	const cell = 'px-2.5 whitespace-nowrap';
	const head =
		'h-touch px-2.5 text-left font-normal whitespace-nowrap text-muted-foreground desktop:h-table-row';
	const note = 'hidden @3xl:table-cell';
</script>

<section aria-labelledby="part-history" class="flex flex-col gap-2">
	<div class="flex flex-wrap items-center justify-between gap-x-5 gap-y-2">
		<h2 id="part-history" class="px-2.5 text-lead font-semibold">History</h2>
		<Segmented label="Show" options={filters} bind:value={filter} />
	</div>
	{#if shown.length === 0}
		<p role="status" class="rounded-xl bg-card px-4 py-5 text-muted-foreground">
			{kept.length === 0 ? 'Nothing logged yet.' : 'None logged yet.'}
		</p>
	{:else}
		<div class="@container">
			<table class="w-full border-separate border-spacing-0">
				<thead>
					<tr>
						<th scope="col" class={head}>Date</th>
						<th scope="col" class={head}>What</th>
						<th scope="col" class={head}>Where</th>
						<th scope="col" class={cn(head, 'text-right')}>Ridden by then</th>
						{#if noted}
							<th scope="col" class={cn(head, note)}>Note</th>
						{/if}
						<th scope="col" class={head}><span class="sr-only">Actions</span></th>
					</tr>
				</thead>
				<tbody>
					{#each shown as row (row.id)}
						{const service = $derived(row.service)}
						{const kind = $derived(row.kind)}
						{const details = $derived(row.service?.details ?? [])}
						<tr class="group h-touch hover:bg-card desktop:h-table-row">
							<td class={cn(cell, 'rounded-l-md text-muted-foreground')}>{row.date}</td>
							<td class={cn(cell, 'w-1/2 max-w-0 min-w-40', details.length > 0 && 'py-1.5')}>
								<span class="flex items-center gap-2.5">
									<ServiceIcon kind={row.icon} class="size-5" />
									<span class="min-w-0">
										<span class="block truncate font-medium" title={row.text}>{row.text}</span>
										{#each details as detail (detail)}
											<span
												class="block truncate text-caption text-muted-foreground"
												title={detail}
											>
												{detail}
											</span>
										{/each}
									</span>
								</span>
							</td>
							<td class={cn(cell, 'truncate', noted ? 'max-w-40' : 'w-1/4 max-w-0 min-w-40')}>
								{row.where}
							</td>
							<td class={cn(cell, 'text-right')}>
								{row.ridden === null ? '' : formatDistance(row.ridden, units)}
							</td>
							{#if noted}
								<td class={cn(cell, note, 'w-1/2 max-w-0 min-w-32 text-muted-foreground')}>
									<span class="block truncate" title={row.note}>{row.note}</span>
								</td>
							{/if}
							<td class="w-0 rounded-r-md pr-1.5">
								<div
									class="flex justify-end text-muted-foreground group-focus-within:text-foreground group-hover:text-foreground"
								>
									{#if service !== null}
										<Button
											variant="ghost"
											size="icon"
											aria-label={`Edit: ${row.text}, ${row.date}`}
											onclick={() => (correcting = service)}
										>
											<PencilSimpleIcon class="size-4.5" aria-hidden="true" />
										</Button>
									{/if}
									{#if kind !== 'mount'}
										<Button
											variant="ghost"
											size="icon"
											aria-label={`Delete: ${row.text}, ${row.date}`}
											onclick={() => {
												removeEntry(kind, row.recordId);
											}}
										>
											<TrashIcon class="size-4.5" aria-hidden="true" />
										</Button>
									{/if}
								</div>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</section>

{#if correcting !== null}
	<EditServiceSheet service={correcting} {partName} onclose={() => (correcting = null)} />
{/if}
