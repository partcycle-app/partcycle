<!-- What a screen shows when it could not be loaded, with a way to go on. -->
<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Button } from '#lib/components/ui/button/index.js';

	const missing = $derived(page.status === 404);
	let trying = $state(false);

	async function retry(): Promise<void> {
		trying = true;
		try {
			await refreshAll();
		} finally {
			trying = false;
		}
	}
</script>

<svelte:head>
	<title>{missing ? 'Not found' : 'Something went wrong'}</title>
</svelte:head>

<main class="mx-auto flex max-w-md flex-col gap-4 px-6 pt-30 pb-8">
	<h1 class="text-heading font-heading tracking-tight">
		{missing ? 'Not found' : 'This page could not be loaded'}
	</h1>
	<p class="text-muted-foreground">
		{missing
			? 'This page does not exist, or what it showed was removed.'
			: 'Check your connection and try again.'}
	</p>
	<div class="flex gap-2">
		{#if !missing}
			<Button onclick={retry} disabled={trying}>{trying ? 'Loading…' : 'Try again'}</Button>
		{/if}
		<Button variant="outline" href={resolve('/(app)')}>To the garage</Button>
	</div>
</main>
