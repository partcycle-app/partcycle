<!-- Four figures as tiles, two by two next to a drawing or all in one row. -->
<script lang="ts">
	import { cn } from '#lib/utils.js';

	let { figures, row = false }: { figures: { label: string; value: string }[]; row?: boolean } =
		$props();
</script>

<dl
	class={cn(
		'grid flex-1 grid-cols-2 gap-segment overflow-hidden rounded-xl *:flex *:min-w-0 *:flex-col *:gap-0.5 *:rounded-xs *:bg-card *:px-4 *:py-2.5',
		row && 'grid-cols-4'
	)}
>
	{#each figures as figure (figure.label)}
		<div>
			<dt class="text-muted-foreground">{figure.label}</dt>
			<dd class="truncate text-lead leading-snug font-semibold" title={figure.value}>
				{figure.value}
			</dd>
		</div>
	{/each}
</dl>
