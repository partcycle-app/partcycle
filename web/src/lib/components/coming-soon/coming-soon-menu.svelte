<!-- The "More" menu in a title row, with entries that do not work yet. -->
<script lang="ts">
	import type { Component, ComponentProps, Snippet } from 'svelte';
	import { DotsThreeIcon, type PathIcon } from 'phosphor-svelte';
	import { buttonVariants } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { cn } from '#lib/utils.js';
	import ComingSoonBadge from './coming-soon-badge.svelte';

	let {
		label,
		items = [],
		children
	}: {
		/** What the menu is about, for screen readers. */
		label: string;
		items?: { icon: Component<ComponentProps<typeof PathIcon>>; label: string }[];
		/** Entries that work, above the others. */
		children?: Snippet;
	} = $props();
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger
		aria-label={`More: ${label}`}
		class={cn(buttonVariants({ variant: 'ghost', size: 'icon' }), '-mr-2')}
	>
		<DotsThreeIcon weight="bold" aria-hidden="true" class="size-6 desktop:size-5" />
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="end" class="w-auto min-w-64">
		{@render children?.()}
		{#each items as { icon: ItemIcon, label: name } (name)}
			<DropdownMenu.Item disabled class="data-disabled:opacity-100">
				<ItemIcon aria-hidden="true" class="text-muted-foreground" />
				<span class="flex-1 text-muted-foreground">{name}</span>
				<ComingSoonBadge />
			</DropdownMenu.Item>
		{/each}
	</DropdownMenu.Content>
</DropdownMenu.Root>
