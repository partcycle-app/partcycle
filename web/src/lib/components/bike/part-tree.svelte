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
	import type { GroupKey, PartGroup, TreeTarget } from '#lib/bike.js';
	import PartRow from './part-row.svelte';
	import { cn } from '#lib/utils.js';
	import type { SvelteSet } from 'svelte/reactivity';

	let {
		groups,
		open,
		highlight = null,
		selected = null,
		hovered = null,
		onselect,
		onhover
	}: {
		groups: PartGroup[];
		/** Keys of the groups that are open. */
		open: SvelteSet<GroupKey>;
		/** Group the user jumped to from the drawing. */
		highlight?: GroupKey | null;
		/** Part shown in the detail panel (wide screens). */
		selected?: string | null;
		/** Part or group whose marker on the drawing is under the pointer. */
		hovered?: TreeTarget | null;
		/** Clicking a row selects it instead of opening its page. */
		onselect?: (id: string) => void;
		/** Pointer or focus on a group header or row, `null` when it leaves. */
		onhover?: (target: TreeTarget | null) => void;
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
				hovered?.part === undefined && hovered?.group === group.key && 'bg-accent',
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
				onmouseenter={() => onhover?.({ group: group.key })}
				onmouseleave={() => onhover?.(null)}
				onfocus={() => onhover?.({ group: group.key })}
				onblur={() => onhover?.(null)}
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
					<PartRow
						{row}
						selected={selected === row.id}
						hovered={hovered?.part === row.id}
						{onselect}
						onhover={onhover === undefined
							? undefined
							: (inside) => {
									onhover(inside ? { part: row.id, group: group.key } : null);
								}}
					/>
				{/each}
			</ul>
		{/if}
	{/each}
</div>
