<!--
  Part tree of the bike overview: groups (Drivetrain, Rear wheel, …) that open
  and close, part rows that open the part page, and a row menu as shortcut.
-->
<script lang="ts">
	import {
		CaretDownIcon,
		CaretRightIcon,
		CheckIcon,
		ClockIcon,
		WarningIcon
	} from 'phosphor-svelte';
	import type { GroupKey, PartGroup } from '#lib/bike.js';
	import PartRow from './part-row.svelte';
	import { cn } from '#lib/utils.js';
	import type { SvelteSet } from 'svelte/reactivity';

	let {
		groups,
		open,
		highlight = null
	}: {
		groups: PartGroup[];
		/** Keys of the groups that are open. */
		open: SvelteSet<GroupKey>;
		/** Group the user jumped to from the drawing. */
		highlight?: GroupKey | null;
	} = $props();

	function toggle(key: GroupKey): void {
		if (open.has(key)) {
			open.delete(key);
		} else {
			open.add(key);
		}
	}
</script>

<div class="flex flex-col">
	{#each groups as group (group.key)}
		{@const expanded = open.has(group.key)}
		<div
			id={`group-${group.key}`}
			class={cn(
				'flex scroll-mt-4 items-center gap-1 rounded-lg border-b border-b-border',
				highlight === group.key && 'bg-selected ring-2 ring-brand ring-inset'
			)}
		>
			<button
				type="button"
				aria-expanded={expanded}
				aria-controls={`parts-${group.key}`}
				onclick={() => {
					toggle(group.key);
				}}
				class="flex min-h-12 min-w-0 flex-1 items-center gap-2.5 pl-1 text-left"
			>
				{#if expanded}
					<CaretDownIcon size={20} aria-hidden="true" />
				{:else}
					<CaretRightIcon size={20} aria-hidden="true" />
				{/if}
				<span class="min-w-0 flex-1 truncate">
					<b class="font-semibold">{group.label}</b>
					<span class="text-muted-foreground">· {group.summary}</span>
				</span>
				{#if group.status === 'due'}
					<span
						class="inline-flex items-center gap-1 rounded-full border-[1.5px] border-status-due-border bg-status-due-bg py-0.5 pr-2.5 pl-2 text-label font-semibold whitespace-nowrap text-status-due"
					>
						<WarningIcon size={14} weight="bold" aria-hidden="true" />
						{group.due} due
					</span>
				{:else if group.status === 'soon'}
					<span
						class="inline-flex items-center gap-1 rounded-full border-[1.5px] border-dashed border-status-soon-border bg-status-soon-bg py-0.5 pr-2.5 pl-2 text-label font-semibold whitespace-nowrap text-status-soon"
					>
						<ClockIcon size={14} weight="bold" aria-hidden="true" />
						{group.soon} soon
					</span>
				{:else}
					<span
						role="img"
						aria-label="All OK"
						class="mr-2 inline-flex size-6 items-center justify-center rounded-full border-[1.5px] border-status-ok-border bg-status-ok-bg text-status-ok"
					>
						<CheckIcon size={14} weight="bold" aria-hidden="true" />
					</span>
				{/if}
			</button>
		</div>
		{#if expanded}
			<ul id={`parts-${group.key}`} class="ml-3.25 border-l-2 pl-3">
				{#each group.rows as row (row.id)}
					<PartRow {row} />
				{/each}
			</ul>
		{/if}
	{/each}
</div>
