<!-- What a part has been through: the distance, the parts on it and its history. -->
<script lang="ts">
	import { ServiceIcon } from '#lib/components/service-icon/index.js';
	import ListRow from '#lib/components/ui/list-row.svelte';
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
		onremind,
		oncorrect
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
		/**
		 * Opens the form to correct a service of the history. The parent has it, as a
		 * form inside the pane would be hidden together with the pane it covers.
		 */
		oncorrect: (service: LoggedService) => void;
	} = $props();

	const idPrefix = $props.id();
	const part = $derived(view.part);
	const mount = $derived(part.mount);

	const label = 'px-4 pb-2 text-small font-medium text-muted-foreground';
</script>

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
				{const service = $derived(entry.service)}
				<ListRow
					title={entry.measured === null ? entry.text : 'Measured'}
					aside={entry.date}
					at={entry.at}
					details={entry.measured === null ? service?.details : [entry.measured]}
					current={entry.id === marked}
					onedit={service === null
						? undefined
						: () => {
								oncorrect(service);
							}}
				>
					{#snippet icon()}
						<ServiceIcon kind={entry.icon} class="size-6 desktop:size-5" />
					{/snippet}
				</ListRow>
			{/each}
		</ol>
	{/if}
</section>
