<!-- How far a guide has come: one bar per step. -->
<script lang="ts">
	import { cn } from '#lib/utils.js';

	let { current, count }: { current: number; count: number } = $props();
</script>

<div class="flex gap-1">
	{#each { length: count }, i (i)}
		<span
			aria-hidden="true"
			class={cn('h-1 flex-1 rounded-full bg-track', i <= current && 'bg-foreground')}
		></span>
	{/each}
	<span class="sr-only">Step {current + 1} of {count}</span>
</div>
