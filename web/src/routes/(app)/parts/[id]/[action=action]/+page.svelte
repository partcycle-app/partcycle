<script lang="ts">
	import { page } from '$app/state';
	import { resolve } from '$app/paths';
	import { CaretLeftIcon } from 'phosphor-svelte';

	const titles = { service: 'Log service', swap: 'Swap part', unmount: 'Unmount' } as const;
	const title = $derived(titles[page.params.action ?? 'service']);
</script>

<svelte:head>
	<title>{title}</title>
</svelte:head>

<!-- Placeholder until the service sheet, swap and unmount flows are built. -->
<main class="mx-auto flex max-w-3xl flex-col gap-4 px-5 pt-11 pb-6">
	<a
		href={resolve('/(app)/parts/[id]', { id: page.params.id ?? '' })}
		class="-ml-1 flex min-h-8 items-center gap-0.5 self-start text-link hover:underline"
	>
		<CaretLeftIcon size={18} aria-hidden="true" />Back
	</a>
	<h1 class="text-heading font-heading tracking-tight">{title}</h1>
	<p class="text-muted-foreground">Coming soon.</p>
</main>
