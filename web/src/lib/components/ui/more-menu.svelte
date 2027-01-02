<!-- The "More" menu in a title row. Its entries are `DropdownMenu.Item`s. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { DotsThreeIcon } from 'phosphor-svelte';
	import { buttonVariants } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { cn } from '#lib/utils.js';

	let {
		label,
		children
	}: {
		/** What the menu is about, for screen readers. */
		label: string;
		children: Snippet;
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
		{@render children()}
	</DropdownMenu.Content>
</DropdownMenu.Root>
