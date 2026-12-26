<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import Settings from '#lib/components/settings/settings.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	// There, the layout shows them.
	const wide = new MediaQuery('min-width: 80rem');
</script>

<svelte:head>
	<title>Settings</title>
</svelte:head>

{#if !wide.current}
	<main class="mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7 pb-6">
		<Settings {data} />
	</main>
{/if}
