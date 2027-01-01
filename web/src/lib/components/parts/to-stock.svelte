<!-- The parts that stay in stock when the one they hang on goes. -->
<script lang="ts">
	import type { SubtreeRow } from '#lib/parts/rows.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import ListRow from '#lib/components/ui/list-row.svelte';

	let { parts }: { parts: SubtreeRow[] } = $props();

	const id = $props.id();
</script>

{#if parts.length > 0}
	<section aria-labelledby={id} class="flex flex-col gap-2">
		<h3 {id} class="px-4 text-small font-medium text-muted-foreground">These parts go to stock</h3>
		<ul class="segments">
			{#each parts as row (row.id)}
				<ListRow title={row.name} aside={row.label}>
					{#snippet icon()}<PartIcon type={row.type} class="size-6 desktop:size-5" />{/snippet}
				</ListRow>
			{/each}
		</ul>
	</section>
{/if}
