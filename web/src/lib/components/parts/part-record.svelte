<!-- What a part has been through: the distance, the parts on it and its history. -->
<script lang="ts">
	import { PencilSimpleIcon } from 'phosphor-svelte';
	import { ServiceIcon } from '#lib/components/service-icon/index.js';
	import EditServiceSheet from '#lib/components/service/edit-service-sheet.svelte';
	import type { HistoryEntry } from '#lib/parts/history.js';
	import type { PartView } from '#lib/parts/part-page.js';
	import { mountedSince } from '#lib/parts/part.js';
	import type { LoggedService } from '#lib/service/texts.js';
	import {
		formatDistance,
		formatHours,
		formatShortDate,
		type UnitSystem
	} from '#lib/shared/format.js';
	import { cn } from '#lib/utils.js';
	import MountedPartRow from './mounted-part-row.svelte';

	let {
		view,
		units,
		now,
		dense = false,
		marked = null,
		onselect,
		onremind
	}: {
		view: PartView;
		units: UnitSystem;
		now: Date;
		/** In a pane, below its title. */
		dense?: boolean;
		/** Entry of the history to mark, by its id. */
		marked?: string | null;
		/** Clicking a mounted part selects it instead of opening its page. */
		onselect?: (id: string) => void;
		/** Opens the form for a reminder of a mounted part in place. */
		onremind?: (id: string) => void;
	} = $props();

	const idPrefix = $props.id();
	const part = $derived(view.part);
	const mount = $derived(part.mount);

	/** The service of the history being corrected. */
	let correcting = $state.raw<LoggedService | null>(null);

	/** With a year in one of them, all days take its width, so the icons line up. */
	const withYear = $derived(view.history.some((entry) => entry.date.includes(',')));

	const label = 'px-4 pb-2 text-small font-medium text-muted-foreground';
	const historyRow = 'flex min-w-0 flex-1 items-center gap-3 px-4 py-2';
</script>

{#snippet event(entry: HistoryEntry)}
	<time
		datetime={entry.at.toISOString()}
		class={cn('flex-none text-small text-muted-foreground', withYear ? 'min-w-24' : 'min-w-14')}
	>
		{entry.date}
	</time>
	<ServiceIcon kind={entry.icon} class="size-5" />
	<span class="min-w-0 flex-1">
		{entry.text}
		{#each entry.service?.details ?? [] as detail (detail)}
			<span class="block text-small font-normal text-muted-foreground">{detail}</span>
		{/each}
	</span>
{/snippet}

<section aria-labelledby={`${idPrefix}-ridden`} class="pt-1.5">
	<svelte:element this={dense ? 'h3' : 'h2'} id={`${idPrefix}-ridden`} class={label}>
		Ridden on this part
	</svelte:element>
	<dl class="grid grid-cols-2 gap-segment *:flex *:flex-col-reverse *:bg-card *:px-4 *:py-3">
		<div class="rounded-l-xl rounded-r-xs">
			<dt class="text-small text-muted-foreground">
				{mount === null ? 'in total' : `mounted ${formatShortDate(mountedSince(mount), now)}`}
			</dt>
			<dd class={cn('font-semibold', dense ? 'text-lead' : 'text-figure')}>
				{formatDistance(part.usage.distance, units)}
			</dd>
		</div>
		<div class="rounded-l-xs rounded-r-xl">
			<dt class="text-small text-muted-foreground">moving</dt>
			<dd class={cn('font-semibold', dense ? 'text-lead' : 'text-figure')}>
				{formatHours(part.usage.moving_time)}
			</dd>
		</div>
	</dl>
</section>

{#if view.children.length > 0}
	<section aria-labelledby={`${idPrefix}-mounted`} class="pt-1.5">
		<svelte:element this={dense ? 'h3' : 'h2'} id={`${idPrefix}-mounted`} class={label}>
			Parts on it
		</svelte:element>
		<ul class="segments">
			{#each view.children as child (child.id)}
				<MountedPartRow row={child} {onselect} {onremind} />
			{/each}
		</ul>
	</section>
{/if}

<section aria-labelledby={`${idPrefix}-history`} class="pt-1.5">
	<svelte:element this={dense ? 'h3' : 'h2'} id={`${idPrefix}-history`} class={label}>
		History
	</svelte:element>
	{#if view.history.length === 0}
		<p class="rounded-xl bg-card px-4 py-3 text-muted-foreground">Nothing logged yet.</p>
	{:else}
		<ol class="segments">
			{#each view.history as entry (entry.id)}
				{const current = $derived(entry.id === marked)}
				<li
					aria-current={current ? 'true' : undefined}
					class={cn(
						'flex min-h-12! overflow-hidden desktop:min-h-table-row!',
						current && 'bg-selected! font-medium'
					)}
				>
					{#if entry.service === null}
						<div class={historyRow}>{@render event(entry)}</div>
					{:else}
						<button
							type="button"
							class={[historyRow, 'cursor-pointer text-left -outline-offset-2 hover:bg-raised']}
							onclick={() => (correcting = entry.service)}
						>
							{@render event(entry)}
							<PencilSimpleIcon
								size={16}
								aria-label="Edit"
								class="flex-none text-muted-foreground"
							/>
						</button>
					{/if}
				</li>
			{/each}
		</ol>
	{/if}
</section>

{#if correcting !== null}
	<EditServiceSheet service={correcting} partName={part.name} onclose={() => (correcting = null)} />
{/if}
