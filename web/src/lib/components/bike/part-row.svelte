<!--
  One part in a list: name, what it is or needs, what is left. It opens the
  part page. With `onselect` (the wide bike page) a click selects the part
  instead, the link stays for a new tab, and a menu has the actions.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		ArrowRightIcon,
		ArrowsLeftRightIcon,
		CaretRightIcon,
		DotsThreeIcon,
		MinusCircleIcon,
		WrenchIcon
	} from 'phosphor-svelte';
	import type { PartRow } from '#lib/bike.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { RemainingValue } from '#lib/components/status/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { cn } from '#lib/utils.js';

	let {
		row,
		icon = false,
		depth = 0,
		selected = false,
		hovered = false,
		onselect,
		onhover
	}: {
		row: PartRow;
		/** With its icon, where no group header above has one. */
		icon?: boolean;
		/** Mounted on the part above it: one step further in. */
		depth?: number;
		/** Shown in the detail panel. */
		selected?: boolean;
		/** Its place in the drawing is under the pointer. */
		hovered?: boolean;
		onselect?: (id: string) => void;
		/** Pointer or focus entered (`true`) or left (`false`) the row. */
		onhover?: (inside: boolean) => void;
	} = $props();

	// The bike itself has no part page; its row logs the service right away.
	const href = $derived(
		row.isBike
			? resolve('/(app)/parts/[id]/[action=action]', { id: row.id, action: 'service' })
			: resolve('/(app)/parts/[id]', { id: row.id })
	);

	function choose(event: MouseEvent): void {
		// Ctrl, Cmd and middle clicks still open the page in a new tab.
		if (onselect === undefined || row.isBike || event.metaKey || event.ctrlKey || event.shiftKey) {
			return;
		}
		event.preventDefault();
		onselect(row.id);
	}
</script>

<li
	class={cn(
		'flex min-h-row-dense items-center rounded-xs bg-panel',
		hovered && 'bg-raised',
		selected && 'bg-selected'
	)}
	onmouseenter={() => onhover?.(true)}
	onmouseleave={() => onhover?.(false)}
	onfocusin={() => onhover?.(true)}
	onfocusout={() => onhover?.(false)}
>
	<!-- eslint-disable svelte/no-navigation-without-resolve -- both paths are resolve()d above -->
	<a
		{href}
		aria-current={selected ? 'true' : undefined}
		onclick={choose}
		class={cn(
			'flex min-w-0 flex-1 items-center gap-3 self-stretch py-1.5 pr-4 pl-13.5 -outline-offset-2 hover:bg-raised',
			icon && 'gap-3.5 pl-4',
			depth > 0 && 'pl-13.5',
			onselect !== undefined && 'pr-1 hover:bg-transparent',
			selected && 'hover:bg-transparent'
		)}
	>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
		{#if icon}<PartIcon type={row.type} />{/if}
		<span class="min-w-0 flex-1">
			<span class="line-clamp-2 leading-snug font-medium wrap-anywhere">{row.name}</span>
			<span class="block text-small text-muted-foreground">{row.note}</span>
		</span>
		<RemainingValue status={row.status} value={row.value} left={row.left} />
		{#if onselect === undefined}
			<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
		{/if}
	</a>
	{#if onselect !== undefined}
		<DropdownMenu.Root>
			<DropdownMenu.Trigger
				aria-label={`Actions: ${row.name}`}
				class="mr-1 flex size-touch flex-none items-center justify-center rounded-full text-muted-foreground -outline-offset-2 hover:bg-raised hover:text-foreground data-[state=open]:bg-raised data-[state=open]:text-foreground desktop:size-dense desktop:rounded-md"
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
	{/if}
</li>
