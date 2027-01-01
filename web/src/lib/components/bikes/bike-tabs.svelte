<!-- The tabs of a bike: parts, log and rides. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { choice, choiceTrack } from '#lib/components/ui/choice.js';
	import { cn } from '#lib/utils.js';

	/** Id of the bike. */
	let { id }: { id: string } = $props();

	const tabs = $derived([
		{ label: 'Parts', href: resolve('/(app)/bikes/[id]', { id }) },
		{ label: 'Log', href: resolve('/(app)/bikes/[id]/log', { id }) },
		{ label: 'Rides', href: resolve('/(app)/bikes/[id]/rides', { id }) }
	]);
</script>

<nav
	aria-label="Bike"
	class={cn('flex lg:self-start xl:self-center', choiceTrack)}
	data-sveltekit-reset={false}
>
	{#each tabs as tab (tab.href)}
		{const active = $derived(page.url.pathname === tab.href)}
		<a
			href={tab.href}
			aria-current={active ? 'page' : undefined}
			class={cn(choice(active), 'flex-1 lg:px-7 xl:px-5')}
		>
			{tab.label}
		</a>
	{/each}
</nav>
