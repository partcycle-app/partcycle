<!-- A key on the keyboard, next to what it does. For the eye only. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { cn } from '#lib/utils.js';

	let { children, class: className }: { children: Snippet; class?: string } = $props();
</script>

<kbd
	aria-hidden="true"
	class={cn(
		'inline-flex h-5 min-w-5 items-center justify-center rounded-xs border border-current/30 px-1 font-sans text-label',
		className
	)}
>
	{@render children()}
</kbd>
