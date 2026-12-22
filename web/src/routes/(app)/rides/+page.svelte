<script lang="ts">
	import { resolve } from '$app/paths';
	import { UploadSimpleIcon } from 'phosphor-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
</script>

<svelte:head>
	<title>Rides</title>
</svelte:head>

<main class="mx-auto max-w-3xl px-5 pt-11">
	<header class="flex items-center justify-between">
		<h1 class="text-heading font-heading tracking-tight">Rides</h1>
		<Button variant="outline" href={resolve('/(app)/rides/import')}>
			<UploadSimpleIcon aria-hidden="true" /> Import
		</Button>
	</header>
	<p class="mt-2 text-muted-foreground">Coming soon.</p>
</main>
