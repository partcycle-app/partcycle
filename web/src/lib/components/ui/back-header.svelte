<!-- Title of a page inside a pane, with the way back to what the pane showed before. -->
<script lang="ts">
	import { CaretLeftIcon } from 'phosphor-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { cn } from '#lib/utils.js';

	let {
		id,
		title,
		note,
		back,
		class: className
	}: {
		/** Of the heading, for the pane's `aria-labelledby`. */
		id?: string;
		title: string;
		note: string;
		back: () => void;
		class?: string;
	} = $props();
</script>

<header class={cn('flex items-center gap-1.5', className)}>
	<Button variant="ghost" size="icon" aria-label="Back" class="-ml-3 flex-none" onclick={back}>
		<CaretLeftIcon class="size-5" aria-hidden="true" />
	</Button>
	<div class="min-w-0">
		<h2 {id} class="text-title leading-tight font-semibold wrap-anywhere">{title}</h2>
		<p class="truncate text-small text-muted-foreground">{note}</p>
	</div>
</header>
