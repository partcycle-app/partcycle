<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { isActive, navItems } from '#lib/components/app/nav.js';
	import Toaster from '#lib/components/app/toaster.svelte';
	import { cn } from '#lib/utils.js';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();
</script>

<div class="min-h-dvh lg:grid lg:grid-cols-[15rem_1fr]">
	<!-- Desktop: navigation on the left with leading icons. -->
	<nav aria-label="Main" class="hidden border-r lg:flex lg:flex-col lg:gap-1 lg:p-4 lg:pt-11">
		{#each navItems as item (item.route)}
			{@const active = isActive(item, page.url.pathname)}
			<a
				href={resolve(item.route)}
				aria-current={active ? 'page' : undefined}
				class={cn(
					'flex min-h-11 items-center gap-3 rounded-lg px-3 font-medium text-muted-foreground hover:bg-accent hover:text-foreground',
					active && 'bg-selected font-semibold text-foreground'
				)}
			>
				<item.icon
					size={20}
					weight={active ? item.activeWeight : 'regular'}
					aria-hidden="true"
					class={active ? 'text-brand' : undefined}
				/>
				{item.label}
			</a>
		{/each}
	</nav>

	<div class="pb-24 lg:pb-0">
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
