<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { CaretLeftIcon } from 'phosphor-svelte';
	import { formatDistance, formatHours } from '#lib/format.js';
	import { cn } from '#lib/utils.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	const bike = $derived(data.bike);
	const units = $derived(data.user.unit_system);
	const model = $derived(
		[[bike.brand, bike.model].filter(Boolean).join(' '), bike.is_default ? 'default bike' : '']
			.filter(Boolean)
			.join(' · ')
	);
	const [distance, distanceUnit] = $derived(formatDistance(bike.usage.distance, units).split(' '));

	const [hours, hoursUnit] = $derived(formatHours(bike.usage.moving_time).split(' '));
	const figure = 'font-mono font-semibold text-foreground tabular-nums';

	// Wide screens show the whole log on the overview, so they need no Log tab.
	const wide = new MediaQuery('min-width: 80rem');
	const logHref = $derived(resolve('/(app)/bikes/[id]/log', { id: bike.id }));
	const tabs = $derived(
		[
			{ label: 'Overview', href: resolve('/(app)/bikes/[id]', { id: bike.id }) },
			{ label: 'Log', href: logHref },
			{ label: 'Rides', href: resolve('/(app)/bikes/[id]/rides', { id: bike.id }) }
		].filter((tab) => !wide.current || tab.href !== logHref || page.url.pathname === logHref)
	);
</script>

<!-- The overview spreads out on wide screens: tree, drawing and part side by side. -->
<main
	class={cn(
		'mx-auto flex max-w-3xl flex-col gap-3.5 px-5 pt-11 pb-6 lg:max-w-6xl lg:pt-6',
		page.route.id === '/(app)/bikes/[id]' && 'xl:max-w-[100rem] xl:px-8'
	)}
>
	<!-- From lg the menu shows the bikes under Garage, so it needs no way back. -->
	<a
		href={resolve('/(app)')}
		class="-ml-1 flex min-h-8 items-center gap-0.5 self-start text-link hover:underline lg:hidden"
	>
		<CaretLeftIcon size={18} aria-hidden="true" />Garage
	</a>
	<header class="flex items-start justify-between gap-4">
		<div class="min-w-0">
			<h1 class="truncate text-heading font-heading tracking-tight">{bike.name}</h1>
			{#if model}
				<p class="truncate text-muted-foreground lg:hidden">{model}</p>
			{/if}
			<!-- Wide screens: the corner is far from the name and sits above the selected part. -->
			<p class="hidden text-muted-foreground lg:block">
				{model ? `${model} · ` : ''}<b class={figure}>{distance}</b>
				{distanceUnit} · <b class={figure}>{hours}</b>
				{hoursUnit} moving
			</p>
		</div>
		<dl class="flex flex-none gap-4 text-right lg:hidden">
			<div class="flex flex-col-reverse">
				<dt class="text-small text-muted-foreground">{distanceUnit}</dt>
				<dd class="font-mono text-lead font-bold tabular-nums">{distance}</dd>
			</div>
			<div class="flex flex-col-reverse">
				<dt class="text-small text-muted-foreground">moving</dt>
				<dd class="font-mono text-lead font-bold tabular-nums">
					{formatHours(bike.usage.moving_time)}
				</dd>
			</div>
		</dl>
	</header>

	<nav aria-label="Bike" class="flex border-b-[1.5px]">
		{#each tabs as tab (tab.href)}
			{@const active = page.url.pathname === tab.href}
			<a
				href={tab.href}
				aria-current={active ? 'page' : undefined}
				class={cn(
					'-mb-[1.5px] flex min-h-11 flex-1 items-center justify-center border-b-[3px] border-transparent text-muted-foreground hover:text-foreground lg:flex-none lg:px-6',
					active && 'border-brand font-bold text-foreground'
				)}
			>
				{tab.label}
			</a>
		{/each}
	</nav>

	{@render children()}
</main>
