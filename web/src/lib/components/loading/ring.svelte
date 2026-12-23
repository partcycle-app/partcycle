<!-- Turning ring that takes the place of an icon while something is saved. -->
<script lang="ts">
	import { cn } from '#lib/utils.js';

	let { class: className }: { class?: string } = $props();
</script>

<svg
	data-ring
	aria-hidden="true"
	viewBox="0 0 20 20"
	fill="none"
	stroke="currentColor"
	stroke-width="2.6"
	stroke-linecap="round"
	class={cn('size-5 flex-none animate-ring motion-reduce:animate-calm', className)}
>
	<circle cx="10" cy="10" r="8" opacity="0.25" />
	<path d="M10 2a8 8 0 0 1 8 8" />
</svg>
