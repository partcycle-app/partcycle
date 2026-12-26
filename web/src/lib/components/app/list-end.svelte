<!-- Under a list: "Load more", and what to do when loading it failed. -->
<script lang="ts" generics="T extends { id: string }">
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { PagedList } from '#lib/paged-list.svelte.js';

	let { list, class: className }: { list: PagedList<T>; class?: string } = $props();
</script>

{#if list.failure !== null}
	<FormError message={list.failure} />
{/if}
{#if list.more}
	<Button
		variant="tonal"
		class={className}
		loading={list.loading}
		onclick={() => {
			list.loadMore();
		}}
	>
		Load more
	</Button>
{:else if list.failure !== null}
	<Button
		variant="tonal"
		class={className}
		loading={list.loading}
		onclick={() => {
			list.retry();
		}}
	>
		Try again
	</Button>
{/if}
