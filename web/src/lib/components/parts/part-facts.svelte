<!-- What is known about a part itself: make, age, notes. -->
<script lang="ts">
	import type { Fact } from '#lib/parts/part-life.js';

	let { facts }: { facts: Fact[] } = $props();
</script>

<section aria-labelledby="part-facts" class="pt-1.5">
	<h3 id="part-facts" class="px-4 pb-2 text-small font-medium text-muted-foreground">
		About this part
	</h3>
	<dl class="segments desktop:text-small">
		{#each facts as fact (fact.label)}
			<div
				class="flex min-h-touch items-center justify-between gap-4 px-4 py-2 desktop:min-h-dense"
			>
				<dt class="flex-none text-muted-foreground">{fact.label}</dt>
				<dd class="min-w-0 text-right font-medium wrap-anywhere whitespace-pre-line">
					{fact.value}
				</dd>
			</div>
		{/each}
	</dl>
</section>
