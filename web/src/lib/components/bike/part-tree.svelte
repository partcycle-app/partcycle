<!--
  Part tree of the bike overview: groups (Drivetrain, Rear wheel, …) that open
  and close, part rows that open the part page, and a row menu as shortcut.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		ArrowRightIcon,
		ArrowsLeftRightIcon,
		CaretDownIcon,
		CaretRightIcon,
		CheckIcon,
		ClockIcon,
		DotsThreeIcon,
		MinusCircleIcon,
		WarningIcon,
		WrenchIcon
	} from 'phosphor-svelte';
	import type { GroupKey, PartGroup } from '#lib/bike.js';
	import { StatusIcon } from '#lib/components/status/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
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
					<li class="flex items-center gap-3 border-b py-1">
						<StatusIcon status={row.status} />
						{#if row.isBike}
							<div class="flex min-h-11 min-w-0 flex-1 flex-col justify-center">
								<p class="truncate font-semibold">{row.name}</p>
								<p class="truncate text-small text-muted-foreground">{row.detail}</p>
							</div>
						{:else}
							<a
								href={resolve('/(app)/parts/[id]', { id: row.id })}
								class="flex min-h-11 min-w-0 flex-1 flex-col justify-center hover:underline"
							>
								<span class="truncate font-semibold">{row.name}</span>
								<span class="truncate text-small text-muted-foreground">{row.detail}</span>
							</a>
						{/if}
						<DropdownMenu.Root>
							<DropdownMenu.Trigger
								aria-label={`Actions: ${row.name}`}
								class="flex size-11 flex-none items-center justify-center rounded-lg text-muted-foreground hover:bg-accent hover:text-foreground data-[state=open]:bg-selected data-[state=open]:text-foreground"
							>
								<DotsThreeIcon size={20} weight="bold" aria-hidden="true" />
							</DropdownMenu.Trigger>
							<DropdownMenu.Content align="end">
								<DropdownMenu.Item>
									{#snippet child({ props })}
										<a
											{...props}
											href={resolve('/(app)/parts/[id]/[action=action]', {
												id: row.id,
												action: 'service'
											})}
										>
											<WrenchIcon aria-hidden="true" />Log service
										</a>
									{/snippet}
								</DropdownMenu.Item>
								{#if !row.isBike}
									<DropdownMenu.Item>
										{#snippet child({ props })}
											<a
												{...props}
												href={resolve('/(app)/parts/[id]/[action=action]', {
													id: row.id,
													action: 'swap'
												})}
											>
												<ArrowsLeftRightIcon aria-hidden="true" />Swap part
											</a>
										{/snippet}
									</DropdownMenu.Item>
									<DropdownMenu.Item>
										{#snippet child({ props })}
											<a
												{...props}
												href={resolve('/(app)/parts/[id]/[action=action]', {
													id: row.id,
													action: 'unmount'
												})}
											>
												<MinusCircleIcon aria-hidden="true" />Unmount
											</a>
										{/snippet}
									</DropdownMenu.Item>
									<DropdownMenu.Item>
										{#snippet child({ props })}
											<a {...props} href={resolve('/(app)/parts/[id]', { id: row.id })}>
												<ArrowRightIcon aria-hidden="true" />Open part
											</a>
										{/snippet}
									</DropdownMenu.Item>
								{/if}
							</DropdownMenu.Content>
						</DropdownMenu.Root>
					</li>
				{/each}
			</ul>
		{/if}
	{/each}
</div>
