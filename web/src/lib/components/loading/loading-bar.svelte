<!-- Bar at the top edge of whatever is loading: the page or the detail pane. -->
<script lang="ts">
	import { cn } from '#lib/utils.js';

	let { class: className }: { class?: string } = $props();
</script>

<div role="progressbar" aria-label="Loading" class={cn('h-1 overflow-hidden bg-track', className)}>
	<div
		class="h-full w-2/5 animate-loading-bar rounded-full bg-foreground motion-reduce:w-full motion-reduce:animate-calm"
	></div>
</div>
