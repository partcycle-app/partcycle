<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { isActive, navItems } from '#lib/components/app/nav.js';
	import Sidebar from '#lib/components/app/sidebar.svelte';
	import Toaster from '#lib/components/app/toaster.svelte';
	import { cn } from '#lib/utils.js';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	const wide = new MediaQuery('min-width: 64rem');
</script>

<div class="min-h-dvh lg:flex">
	<!-- Wide screens: the menu on the left, open or closed. -->
	{#if wide.current}
		<Sidebar />
	{/if}

	<div class="pb-24 lg:min-w-0 lg:flex-1 lg:pb-0">
		{@render children()}
	</div>

	<!-- Mobile: tab bar at the bottom. -->
	<nav
		aria-label="Main"
		class="fixed inset-x-0 bottom-0 flex h-21 justify-around border-t bg-background pt-2.5 pb-[env(safe-area-inset-bottom)] lg:hidden"
	>
		{#each navItems as item (item.route)}
			{@const active = isActive(item, page.url.pathname)}
			<a
				href={resolve(item.route)}
				aria-current={active ? 'page' : undefined}
				class={cn(
					'flex min-h-11 min-w-16 flex-col items-center gap-1 text-label font-medium text-muted-foreground',
					active && 'font-bold text-foreground'
				)}
			>
				<item.icon
					size={24}
					weight={active ? item.activeWeight : item.path === '/more' ? 'bold' : 'regular'}
					aria-hidden="true"
					class={active ? 'text-brand' : undefined}
				/>
				{item.label}
			</a>
		{/each}
	</nav>
</div>

<Toaster />
