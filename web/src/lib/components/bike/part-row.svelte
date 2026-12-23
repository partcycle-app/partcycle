<!--
  One part in a tree: status, name and what needs doing, the row menu as shortcut.
  With `onselect` (the wide bike page) a click selects the part instead of
  opening its page; the link stays for a new tab.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		ArrowRightIcon,
		ArrowsLeftRightIcon,
		DotsThreeIcon,
		MinusCircleIcon,
		WrenchIcon
	} from 'phosphor-svelte';
	import type { PartRow } from '#lib/bike.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { StatusChip } from '#lib/components/status/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { cn } from '#lib/utils.js';

	let {
		row,
		class: className,
		selected = false,
		hovered = false,
		onselect,
		onhover
	}: {
		row: PartRow;
		class?: string;
		/** Shown in the detail panel. */
		selected?: boolean;
		/** Its marker on the drawing is under the pointer. */
		hovered?: boolean;
		onselect?: (id: string) => void;
		/** Pointer or focus entered (`true`) or left (`false`) the row. */
		onhover?: (inside: boolean) => void;
	} = $props();

	function choose(event: MouseEvent): void {
		// Ctrl, Cmd and middle clicks still open the page in a new tab.
		if (onselect === undefined || event.metaKey || event.ctrlKey || event.shiftKey) {
			return;
		}
		event.preventDefault();
		onselect(row.id);
	}
</script>

<li
	class={cn(
		'relative flex items-center gap-3 border-b py-1',
		hovered && 'bg-accent ring-1 ring-border-strong ring-inset',
		selected && 'bg-selected',
		className
	)}
	onmouseenter={() => onhover?.(true)}
	onmouseleave={() => onhover?.(false)}
	onfocusin={() => onhover?.(true)}
	onfocusout={() => onhover?.(false)}
>
	{#if selected}
		<span aria-hidden="true" class="absolute inset-y-1 -left-px w-[3px] rounded-full bg-brand"
		></span>
	{/if}
	<PartIcon type={row.type} class="mx-1.5" />
	{#if row.isBike}
		<div class="flex min-h-11 min-w-0 flex-1 flex-col justify-center">
			<p class="truncate font-semibold">{row.name}</p>
			<p class="truncate text-small text-muted-foreground">{row.detail}</p>
		</div>
	{:else}
		<a
			href={resolve('/(app)/parts/[id]', { id: row.id })}
			aria-current={selected ? 'true' : undefined}
			onclick={choose}
			class={cn(
				'flex min-h-11 min-w-0 flex-1 flex-col justify-center',
				onselect === undefined && 'hover:underline'
			)}
		>
			<span class="truncate font-semibold">{row.name}</span>
			<span class="truncate text-small text-muted-foreground">{row.detail}</span>
		</a>
	{/if}
	<StatusChip status={row.status} />
	<DropdownMenu.Root>
		<DropdownMenu.Trigger
			aria-label={`Actions: ${row.name}`}
			class="flex size-touch flex-none items-center justify-center rounded-full text-muted-foreground hover:bg-accent hover:text-foreground data-[state=open]:bg-selected data-[state=open]:text-foreground desktop:size-dense desktop:rounded-md"
		>
			<DotsThreeIcon size={20} weight="bold" aria-hidden="true" />
		</DropdownMenu.Trigger>
		<DropdownMenu.Content align="end">
			{#if row.serviceable}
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
			{/if}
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
