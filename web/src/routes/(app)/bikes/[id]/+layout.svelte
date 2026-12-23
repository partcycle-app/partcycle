<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import PageHeader from '#lib/components/app/page-header.svelte';
	import BikeDrawing from '#lib/components/bike/bike-drawing.svelte';
	import { formatDistance, formatHours } from '#lib/format.js';
	import { cn } from '#lib/utils.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	const bike = $derived(data.bike);
	const units = $derived(data.user.unit_system);
	const note = $derived(
		[
			[bike.brand, bike.model].filter(Boolean).join(' '),
			formatDistance(bike.usage.distance, units),
			`${formatHours(bike.usage.moving_time)} moving`,
			bike.is_default ? 'default bike' : ''
		]
			.filter(Boolean)
			.join(', ')
	);

	// Below the menu's width the drawing stays above all three tabs.
	const menu = new MediaQuery('min-width: 64rem');
	// Wide screens show the whole log next to the parts, so they need no Log tab.
	const wide = new MediaQuery('min-width: 80rem');
	const logHref = $derived(resolve('/(app)/bikes/[id]/log', { id: bike.id }));
	const tabs = $derived(
		[
			{ label: 'Parts', href: resolve('/(app)/bikes/[id]', { id: bike.id }) },
			{ label: 'Log', href: logHref },
			{ label: 'Rides', href: resolve('/(app)/bikes/[id]/rides', { id: bike.id }) }
		].filter((tab) => !wide.current || tab.href !== logHref || page.url.pathname === logHref)
	);
</script>

<!-- The parts spread out on wide screens: drawing, parts and one part side by side. -->
<main
	class={cn(
		'mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7 pb-6 lg:max-w-6xl lg:px-7 lg:pt-5 desktop:text-small',
		page.route.id === '/(app)/bikes/[id]' && 'xl:max-w-[100rem]'
	)}
>
	<PageHeader
		title={bike.name}
		back={{ href: resolve('/(app)'), label: 'Garage', phone: true }}
		{note}
	/>

	{#if !menu.current}
		<div class="mx-auto w-full max-w-67.5">
			<!-- Bikes without a type yet get the gravel outline. -->
			<BikeDrawing drawing={bike.bike_type ?? 'gravel'} parts={data.overview.drawn} />
		</div>
	{/if}

	<nav aria-label="Bike" class="flex gap-segment lg:self-start" data-sveltekit-noscroll>
		{#each tabs as tab (tab.href)}
			{const active = $derived(page.url.pathname === tab.href)}
			<a
				href={tab.href}
				aria-current={active ? 'page' : undefined}
				class={cn(
					'flex h-touch flex-1 items-center justify-center rounded-sm bg-raised font-medium first:rounded-l-full last:rounded-r-full hover:bg-selected lg:px-7 desktop:h-dense desktop:text-small',
					active && 'rounded-full bg-foreground font-semibold text-background hover:bg-foreground'
				)}
			>
				{tab.label}
			</a>
		{/each}
	</nav>

	{@render children()}
</main>
