<!--
  Parts of a bike in groups (Drivetrain, Rear wheel, …) that open and close. A
  closed group shows the part that comes up first; a row opens the part page.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { resolve } from '$app/paths';
	import { CaretDownIcon, CaretUpIcon, PlusIcon } from 'phosphor-svelte';
	import type { FreeSlot, PartGroup } from '#lib/parts/rows.js';
	import type { GroupKey } from '#lib/parts/labels.js';
	import { PartIcon, type IconFor } from '#lib/components/part-icon/index.js';
	import { RemainingValue } from '#lib/components/status/index.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import PartRow from '#lib/components/parts/part-row.svelte';
	import type { SvelteSet } from 'svelte/reactivity';

	let {
		groups,
		units,
		first,
		open
	}: {
		groups: PartGroup[];
		units: UnitSystem;
		/** The first segment, e.g. the due card. */
		first?: Snippet;
		/** Keys of the groups that are open. */
		open: SvelteSet<GroupKey>;
	} = $props();

	const groupIcons: Record<GroupKey, IconFor> = {
		drivetrain: 'cassette',
		rear_wheel: 'rear_wheel',
		front_wheel: 'front_wheel',
		brakes: 'brake',
		suspension: 'fork',
		cockpit: 'cockpit',
		frame: 'bike'
	};

	function add(free: FreeSlot): string {
		const search = new URLSearchParams({
			type: free.type,
			parent: free.parent,
			slot: free.slot
		});
		return `${resolve('/(app)/parts/new')}?${search.toString()}`;
	}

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
			class="flex items-center gap-3.5 px-4 py-2.5 text-left hover:bg-raised"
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
					<PartRow {row} {units} />
				{/each}
				{#each group.free as free (`${free.parent}:${free.slot}`)}
					<li class="flex min-h-row-dense items-center rounded-xs bg-panel">
						<!-- eslint-disable svelte/no-navigation-without-resolve -- add() resolve()s the path -->
						<a
							href={add(free)}
							class="flex min-w-0 flex-1 items-center gap-3 self-stretch py-1.5 pr-4 pl-13.5 -outline-offset-2 hover:bg-raised"
						>
							<!-- eslint-enable svelte/no-navigation-without-resolve -->
							<span class="min-w-0 flex-1">
								<span class="block leading-snug font-medium">{free.label}</span>
								<span class="block text-small text-muted-foreground">
									{free.slot === 'fork'
										? 'Nothing mounted, holds the front wheel'
										: 'Nothing mounted'}
								</span>
							</span>
							<PlusIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
							<span class="text-small font-semibold">Add</span>
						</a>
					</li>
				{/each}
			</ul>
		{/if}
	{/each}
</div>
