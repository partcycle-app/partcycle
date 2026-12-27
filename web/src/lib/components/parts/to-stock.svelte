<!-- The parts that stay in stock when the one they hang on goes. -->
<script lang="ts">
	import type { SubtreeRow } from '#lib/parts/rows.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';

	let { parts }: { parts: SubtreeRow[] } = $props();

	const id = $props.id();
</script>

{#if parts.length > 0}
	<section aria-labelledby={id} class="flex flex-col gap-2">
		<h3 {id} class="px-4 text-small font-medium text-muted-foreground">These parts go to stock</h3>
		<ul class="segments">
			{#each parts as row (row.id)}
				<li class="flex min-h-row-dense! items-center gap-3.5 px-4 py-2">
					<PartIcon type={row.type} />
					<span class="min-w-0 flex-1 font-medium wrap-anywhere">{row.name}</span>
					<span class="text-small text-muted-foreground">{row.label}</span>
				</li>
			{/each}
		</ul>
	</section>
{/if}
