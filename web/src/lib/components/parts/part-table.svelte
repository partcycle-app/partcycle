<!--
  Parts of a bike on a wide screen: one line each, in groups with the urgent
  ones first. A click on a column sorts all parts by it, a third click brings
  the groups back. A row selects its part, a double click opens the part's page;
  its actions show under the pointer.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		ArrowDownIcon,
		ArrowRightIcon,
		ArrowsLeftRightIcon,
		ArrowUpIcon,
		DotsThreeIcon,
		MinusCircleIcon,
		PlusCircleIcon,
		PlusIcon,
		WrenchIcon
	} from 'phosphor-svelte';
	import type { FreeSlot, PartGroup, PartRow } from '#lib/parts/rows.js';
	import { ServiceIcon } from '#lib/components/service-icon/index.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { RemainingValue } from '#lib/components/status/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { formatDistance, formatShortDate, type UnitSystem } from '#lib/shared/format.js';
	import type { PartAction } from '#lib/parts/part-action.js';
	import { nextSort, type Sort, type SortKey } from '#lib/parts/table.js';
	import { cn, inPlace } from '#lib/utils.js';
	import SetUpLink from './set-up-link.svelte';

	let {
		groups,
		columns = ['name', 'type', 'next', 'left', 'ridden', 'last'],
		sort = $bindable(),
		units,
		selected,
		hovered,
		onselect,
		onopen,
		onhover,
		onaction,
		onadd
	}: {
		/** One group without a label for a plain list. */
		groups: (Pick<PartGroup, 'rows'> & {
			key: string;
			label: string | null;
			free?: FreeSlot[];
		})[];
		columns?: SortKey[];
		sort: Sort | null;
		units: UnitSystem;
		selected: string | null;
		/** Part under the pointer in the drawing. */
		hovered: string | null;
		onselect: (id: string) => void;
		/** Opens the page of a part, after its clicks have selected it. */
		onopen: (id: string) => void;
		/** Part under the pointer in the table, `null` when it leaves. */
		onhover?: (id: string | null) => void;
		onaction: (id: string, action: PartAction) => void;
		/** Fills a spot without a part. */
		onadd: (free: FreeSlot) => void;
	} = $props();

	const now = new Date();

	// Narrow tables drop what the pane says anyway.
	const known: Record<SortKey, { label: string; class?: string }> = {
		name: { label: 'Part' },
		bike: { label: 'Bike' },
		type: { label: 'Type', class: 'hidden @4xl:table-cell' },
		next: { label: 'Next service', class: 'hidden @2xl:table-cell' },
		left: { label: 'Left' },
		ridden: { label: 'Ridden', class: 'hidden text-right @xl:table-cell' },
		last: { label: 'Last service', class: 'hidden @5xl:table-cell' }
	};

	const cell = 'px-2.5';
	const action =
		'flex size-touch items-center justify-center rounded-md hover:bg-background/50 data-[state=open]:bg-background/50 desktop:size-8';

	/** The part the current click or double click began on. */
	let clicked: string | null = null;

	function sheet(row: PartRow, name: PartAction): string {
		const path = resolve('/(app)/parts/[id]/[action=action]', { id: row.id, action: name });
		return row.isBike ? `${path}?bike` : path;
	}
</script>

<!--
  On the window: while the first click opens the pane with a transition, the
  browser gives the second one to the page instead of the row.
-->
<svelte:window
	onclickcapture={(event: MouseEvent) => {
		if (event.detail === 1) {
			clicked = null;
		}
	}}
	ondblclick={() => {
		if (clicked !== null) {
			onopen(clicked);
		}
	}}
/>

{#snippet line(row: PartRow)}
	{const current = $derived(row.id === selected)}
	<tr
		data-row={row.id}
		class={cn(
			'group relative h-touch hover:bg-card desktop:h-table-row',
			row.id === hovered && 'bg-card',
			current && 'bg-selected hover:bg-selected'
		)}
		onmouseenter={() => {
			onhover?.(row.id);
		}}
		onmouseleave={() => {
			onhover?.(null);
		}}
	>
		<td class={cn(cell, 'w-full max-w-0 min-w-40 rounded-l-md')}>
			<!-- The link covers the row, so all of it can be clicked. -->
			<!-- eslint-disable svelte/no-navigation-without-resolve -- both paths are resolve()d -->
			<a
				href={row.isBike ? sheet(row, 'service') : resolve('/(app)/parts/[id]', { id: row.id })}
				aria-current={current ? 'true' : undefined}
				title={row.next === null ? row.name : `${row.name}: ${row.next}`}
				{...inPlace(() => {
					if (row.isBike) {
						// The bike itself has no details, only services.
						onaction(row.id, 'service');
					} else {
						clicked = row.id;
						onselect(row.id);
					}
				})}
				class="flex items-center gap-3 outline-none after:absolute after:inset-0 after:rounded-md after:-outline-offset-2 after:outline-ring focus-visible:after:outline-2"
			>
				<!-- eslint-enable svelte/no-navigation-without-resolve -->
				<PartIcon type={row.type} class="size-5" />
				<span class="truncate font-medium">{row.name}</span>
			</a>
		</td>
		{#each columns.slice(1) as key (key)}
			<td
				class={cn(
					cell,
					'whitespace-nowrap',
					['bike', 'type', 'last'].includes(key) && 'text-muted-foreground',
					known[key].class
				)}
			>
				{#if key === 'left'}
					{#if row.left !== null}
						<span class="flex items-center gap-3">
							{#if row.nextKind !== null}
								<!-- Stands in for the column "Next service" where that has no room. -->
								<span class="text-muted-foreground @2xl:hidden">
									<ServiceIcon kind={row.nextKind} class="size-4.5" />
									<span class="sr-only">{row.next}</span>
								</span>
							{/if}
							<RemainingValue
								status={row.status}
								value={row.value}
								left={row.left}
								class="flex-row-reverse items-center justify-end gap-3 *:font-medium"
							/>
						</span>
					{:else if row.suggested}
						<!-- Above the link that covers the row. -->
						<SetUpLink
							id={row.id}
							label={`Set up reminder for ${row.name}`}
							onopen={() => {
								onaction(row.id, 'remind');
							}}
							class="relative z-1 -ml-2.5 px-2.5 desktop:h-8 desktop:min-h-0"
						/>
					{/if}
				{:else if key === 'bike'}
					{row.bike ?? 'In stock'}
				{:else if key === 'type'}
					{row.label}
				{:else if key === 'next'}
					{#if row.suggested}
						<span class="text-muted-foreground">No reminder</span>
					{:else if row.nextKind !== null}
						<span class="flex items-center gap-2">
							<ServiceIcon kind={row.nextKind} class="size-4.5 text-muted-foreground" />
							{row.next}
						</span>
					{/if}
				{:else if key === 'ridden'}
					{formatDistance(row.distance, units)}
				{:else if key === 'last' && row.lastService !== null}
					{formatShortDate(row.lastService, now)}
				{/if}
			</td>
		{/each}
		<td class="rounded-r-md pr-1.5">
			<div
				class={cn(
					'relative z-1 flex justify-end desktop:opacity-0 desktop:group-focus-within:opacity-100 desktop:group-hover:opacity-100 desktop:has-data-[state=open]:opacity-100',
					current && 'desktop:opacity-100'
				)}
			>
				{#if row.serviceable}
					<button
						type="button"
						aria-label={`Log service for ${row.name}`}
						title="Log service"
						class={action}
						onclick={() => {
							onaction(row.id, 'service');
						}}
					>
						<WrenchIcon size={18} aria-hidden="true" />
					</button>
				{/if}
				{#if row.mountable === true}
					<button
						type="button"
						aria-label={`Mount ${row.name}`}
						title="Mount"
						class={action}
						onclick={() => {
							onaction(row.id, 'mount');
						}}
					>
						<PlusCircleIcon size={18} aria-hidden="true" />
					</button>
				{/if}
				{#if !row.isBike && row.mounted !== false}
					<button
						type="button"
						aria-label={`Swap ${row.name}`}
						title="Swap"
						class={action}
						onclick={() => {
							onaction(row.id, 'swap');
						}}
					>
						<ArrowsLeftRightIcon size={18} aria-hidden="true" />
					</button>
					<DropdownMenu.Root>
						<DropdownMenu.Trigger aria-label={`More: ${row.name}`} title="More" class={action}>
							<DotsThreeIcon size={18} weight="bold" aria-hidden="true" />
						</DropdownMenu.Trigger>
						<DropdownMenu.Content align="end">
							<DropdownMenu.Item
								onSelect={() => {
									onaction(row.id, 'unmount');
								}}
							>
								<MinusCircleIcon aria-hidden="true" />Unmount
							</DropdownMenu.Item>
							<DropdownMenu.Item>
								{#snippet child({ props })}
									<a {...props} href={resolve('/(app)/parts/[id]', { id: row.id })}>
										<ArrowRightIcon aria-hidden="true" />Open part page
									</a>
								{/snippet}
							</DropdownMenu.Item>
						</DropdownMenu.Content>
					</DropdownMenu.Root>
				{/if}
			</div>
		</td>
	</tr>
{/snippet}

<div class="@container">
	<table class="w-full border-separate border-spacing-0">
		<thead>
			<tr>
				{#each columns as key (key)}
					{const column = $derived(known[key])}
					{const active = $derived(sort?.key === key ? sort : null)}
					<th
						scope="col"
						aria-sort={active === null ? undefined : active.descending ? 'descending' : 'ascending'}
						class={cn('h-touch p-0 text-left font-normal desktop:h-table-row', column.class)}
					>
						<button
							type="button"
							onclick={() => {
								sort = nextSort(sort, key);
							}}
							class={cn(
								'inline-flex h-full items-center gap-1 rounded-md px-2.5 whitespace-nowrap text-muted-foreground hover:text-foreground',
								active !== null && 'font-semibold text-foreground'
							)}
						>
							{column.label}
							{#if active !== null}
								{const Arrow = $derived(active.descending ? ArrowDownIcon : ArrowUpIcon)}
								<Arrow size={14} weight="bold" aria-hidden="true" />
							{/if}
						</button>
					</th>
				{/each}
				<th scope="col"><span class="sr-only">Actions</span></th>
			</tr>
		</thead>
		{#each groups as group (group.key)}
			<tbody>
				{#if group.label !== null}
					<tr>
						<th
							scope="rowgroup"
							colspan={columns.length + 1}
							class="px-2.5 pt-3 pb-1.5 text-left font-semibold"
						>
							{group.label}
							<span class="font-normal text-muted-foreground">{group.rows.length}</span>
						</th>
					</tr>
				{/if}
				{#each group.rows as row (row.id)}
					{@render line(row)}
				{/each}
				{#each group.free ?? [] as free (`${free.parent}:${free.slot}`)}
					<tr class="relative h-touch hover:bg-card desktop:h-table-row">
						<td class={cn(cell, 'rounded-l-md')}>
							<span class="flex items-center gap-3">
								<PartIcon type={free.type} class="size-5" />
								<span class="font-medium">{free.label}</span>
							</span>
						</td>
						<td colspan={columns.length} class="rounded-r-md pr-1.5 pl-2.5">
							<span class="flex items-center justify-between gap-3">
								<span class="text-muted-foreground">Nothing mounted</span>
								<!-- The button covers the row, so all of it can be clicked. -->
								<button
									type="button"
									aria-label={`Add ${free.label}`}
									onclick={() => {
										onadd(free);
									}}
									class="flex h-8 items-center gap-1.5 px-2 font-semibold outline-none after:absolute after:inset-0 after:rounded-md after:-outline-offset-2 after:outline-ring focus-visible:after:outline-2"
								>
									<PlusIcon size={16} weight="bold" aria-hidden="true" />Add
								</button>
							</span>
						</td>
					</tr>
				{/each}
			</tbody>
		{/each}
	</table>
</div>
