<!--
  Parts of a bike in groups (Drivetrain, Rear wheel, …) that open and close. A
  closed group shows the part that comes up first; a row opens the part page.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { CaretDownIcon, CaretUpIcon } from 'phosphor-svelte';
	import type { GroupKey, PartGroup, TreeTarget } from '#lib/bike.js';
	import { PartIcon, type IconFor } from '#lib/components/part-icon/index.js';
	import { RemainingValue } from '#lib/components/status/index.js';
	import PartRow from './part-row.svelte';
	import { cn } from '#lib/utils.js';
	import type { SvelteSet } from 'svelte/reactivity';

	let {
		groups,
		first,
		open,
		selected = null,
		hovered = null,
		onselect,
		onhover
	}: {
		groups: PartGroup[];
		/** The first segment, e.g. the due card. */
		first?: Snippet;
		/** Keys of the groups that are open. */
		open: SvelteSet<GroupKey>;
		/** Part shown in the detail panel (wide screens). */
		selected?: string | null;
		/** Part under the pointer in the drawing; a closed group lights up for it. */
		hovered?: TreeTarget | null;
		/** Clicking a row selects it instead of opening its page. */
		onselect?: (id: string) => void;
		/** Pointer or focus on a group header or row, `null` when it leaves. */
		onhover?: (target: TreeTarget | null) => void;
	} = $props();

	const groupIcons: Record<GroupKey, IconFor> = {
		drivetrain: 'cassette',
		rear_wheel: 'rear_wheel',
		front_wheel: 'front_wheel',
		brakes: 'pads',
		suspension: 'fork',
		cockpit: 'cockpit',
		frame: 'bike'
	};

	function toggle(key: GroupKey): void {
		if (open.has(key)) {
			open.delete(key);
		} else {
			open.add(key);
		}
	}
</script>

<div class="segments">
	{@render first?.()}
	{#each groups as group (group.key)}
		{const expanded = $derived(open.has(group.key))}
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
			class={cn(
				'flex items-center gap-3.5 px-4 py-2.5 text-left hover:bg-raised',
				!expanded && hovered?.group === group.key && 'bg-raised'
			)}
		>
			<PartIcon type={groupIcons[group.key]} />
			<span class="min-w-0 flex-1">
				<span class="block font-medium">{group.label}</span>
				{#if !expanded}
					<span class="line-clamp-2 text-small text-muted-foreground">{group.summary}</span>
				{/if}
			</span>
			{#if expanded}
				<span class="flex-none text-small text-muted-foreground">{group.count}</span>
				<CaretUpIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
			{:else}
				{#if group.value !== null}
					<RemainingValue status={group.status} value={group.value} left={group.left} />
				{/if}
				<CaretDownIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
			{/if}
		</button>
		{#if expanded}
			<!-- One segment of its own, so the last row gets the round corners of the list. -->
			<ul
				id={`parts-${group.key}`}
				class="grid grid-cols-[minmax(0,1fr)] gap-segment overflow-hidden bg-transparent!"
			>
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
