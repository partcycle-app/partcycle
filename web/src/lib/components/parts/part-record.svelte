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

	const label = 'px-4 pb-2 text-small font-medium text-muted-foreground';
	const historyRow = 'flex min-w-0 flex-1 gap-3 px-4 py-3';
</script>

{#snippet event(entry: HistoryEntry)}
	{const details = $derived(entry.measured === null ? entry.service?.details : [entry.measured])}
	<span class="flex h-lh items-center"><ServiceIcon kind={entry.icon} class="size-5" /></span>
	<span class="min-w-0 flex-1">
		<span class="flex items-baseline justify-between gap-2">
			<span class="min-w-0 font-medium wrap-anywhere">
				{entry.measured === null ? entry.text : 'Measured'}
			</span>
			<span class="relative flex flex-none items-center gap-2 text-small text-muted-foreground">
				{#if entry.service !== null}
					<!-- Under the mouse it lies over the end of a long title, so nothing moves. -->
					<span
						class="desktop:absolute desktop:right-full desktop:bg-raised desktop:px-2 desktop:text-foreground desktop:opacity-0 desktop:group-hover:opacity-100 desktop:group-focus-visible:opacity-100"
					>
						<PencilSimpleIcon size={16} aria-label="Edit" />
					</span>
				{/if}
				<time datetime={entry.at.toISOString()}>{entry.date}</time>
			</span>
		</span>
		{#each details ?? [] as detail (detail)}
			<span class="mt-0.5 block text-small text-muted-foreground">{detail}</span>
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
					class={cn('flex min-h-0! overflow-hidden', current && 'bg-selected!')}
				>
					{#if entry.service === null}
						<div class={historyRow}>{@render event(entry)}</div>
					{:else}
						<button
							type="button"
							class={[
								historyRow,
								'group cursor-pointer text-left -outline-offset-2 hover:bg-raised focus-visible:bg-raised'
							]}
							onclick={() => (correcting = entry.service)}
						>
							{@render event(entry)}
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
