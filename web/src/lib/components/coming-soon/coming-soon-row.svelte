<!-- Row of a segmented list. -->
<script lang="ts">
	import type { Component, ComponentProps } from 'svelte';
	import type { PathIcon } from 'phosphor-svelte';
	import ComingSoonBadge from './coming-soon-badge.svelte';

	let {
		icon: RowIcon,
		title,
		note = ''
	}: {
		icon: Component<ComponentProps<typeof PathIcon>>;
		title: string;
		note?: string;
	} = $props();
</script>

<div class="flex items-center gap-3.5 px-4 py-2 text-muted-foreground">
	<RowIcon size={24} aria-hidden="true" class="flex-none" />
	<div class="min-w-0 flex-1">
		<p class="font-medium">{title}</p>
		{#if note !== ''}
			<p class="text-small">{note}</p>
		{/if}
	</div>
	<ComingSoonBadge />
</div>
