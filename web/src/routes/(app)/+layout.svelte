<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { isActive, navItems } from '#lib/components/app/nav.js';
	import Sidebar from '#lib/components/app/sidebar.svelte';
	import Toaster from '#lib/components/app/toaster.svelte';
	import { loadToResolve } from '#lib/menu.js';
	import { cn } from '#lib/utils.js';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	const wide = new MediaQuery('min-width: 64rem');

	// Rides that need a decision, on the tab bar. Like the side menu it loads on
	// its own, and again with every change of page data.
	let toResolve = $state<string | null>(null);
	$effect(() => {
		if (wide.current || !('user' in page.data)) {
			return;
		}
		let current = true;
		loadToResolve().then(
			(count) => {
				if (current) {
					toResolve = count;
				}
			},
			() => {
				// Keep what is there; the page itself reports a server that is down.
			}
		);
		return () => {
			current = false;
		};
	});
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
		class="fixed inset-x-0 bottom-0 box-content grid h-nav-bar grid-cols-4 bg-panel px-3 pb-[env(safe-area-inset-bottom)] view-transition-still lg:hidden"
	>
		{#each navItems as item (item.route)}
			{const active = $derived(isActive(item, page.url.pathname))}
			<a
				href={resolve(item.route)}
				aria-current={active ? 'page' : undefined}
				class={cn(
					'flex flex-col items-center justify-center gap-0.5 text-label font-medium text-muted-foreground',
					active && 'font-semibold text-foreground'
				)}
			>
				<span
					class={cn(
						'relative flex h-8 w-14 items-center justify-center rounded-full',
						active && 'bg-selected'
					)}
				>
					<item.icon
						size={24}
						weight={active ? item.activeWeight : item.path === '/more' ? 'bold' : 'regular'}
						aria-hidden="true"
					/>
					{#if item.path === '/rides' && toResolve !== null}
						<span
							class="absolute -top-0.5 left-8 min-w-4.5 rounded-full bg-foreground px-1.25 text-center text-label leading-4.5 font-semibold text-background"
						>
							{toResolve}<span class="sr-only"> to resolve,</span>
						</span>
					{/if}
				</span>
				{item.label}
			</a>
		{/each}
	</nav>
</div>

<Toaster />
