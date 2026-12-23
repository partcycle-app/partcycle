<!--
  Main menu on wide screens. Open it shows names and counts, closed only icons;
  the icons stay where they are. The bikes belong to Garage: indented below it,
  or in one frame with it when closed.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Tooltip } from 'bits-ui';
	import {
		GearIcon,
		HouseIcon,
		PackageIcon,
		PathIcon,
		ListIcon,
		UploadSimpleIcon
	} from 'phosphor-svelte';
	import { attention, loadMenu, readMenuOpen, storeMenuOpen, type MenuData } from '#lib/menu.js';
	import { cn } from '#lib/utils.js';
	import type { LayoutData } from '../../../routes/(app)/$types';
	import MenuItem from './menu-item.svelte';

	let open = $state(readMenuOpen(localStorage));
	function toggle(): void {
		open = !open;
		storeMenuOpen(localStorage, open);
	}

	// Not in the layout's load: pages shouldn't wait for the menu, and phones
	// don't show it. New page data means a navigation or a change that was saved.
	let menu = $state.raw<MenuData>({ bikes: [], toResolve: null });
	$effect(() => {
		let current = true;
		const { user } = page.data as LayoutData;
		loadMenu(user.unit_system).then(
			(loaded) => {
				if (current) {
					menu = loaded;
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

	const path = $derived(page.url.pathname);
	const currentBike = $derived(
		menu.bikes.find((bike) =>
			`${path}/`.startsWith(`${resolve('/(app)/bikes/[id]', { id: bike.id })}/`)
		)?.id
	);
	const inGarage = $derived(
		path === resolve('/(app)') || (path.startsWith('/bikes/') && currentBike === undefined)
	);
	const importing = $derived(path === resolve('/(app)/rides/import'));
	const inRides = $derived(path.startsWith(resolve('/(app)/rides')) && !importing);
	const inParts = $derived(path.startsWith(resolve('/(app)/parts')));
	const inSettings = $derived(path.startsWith(resolve('/(app)/more')));
</script>

<Tooltip.Provider delayDuration={300}>
	<nav
		aria-label="Main"
		class={cn(
			'sticky top-0 flex h-dvh flex-none flex-col gap-segment overflow-y-auto bg-panel px-3 py-4',
			open ? 'w-menu' : 'w-menu-closed'
		)}
	>
		<div class="mb-1.5 flex-none pl-1">
			<button
				type="button"
				onclick={toggle}
				aria-label={open ? 'Close menu' : 'Open menu'}
				title={open ? 'Close menu' : 'Open menu'}
				class="flex size-10 items-center justify-center rounded-full hover:bg-raised"
			>
				<ListIcon size={20} aria-hidden="true" />
			</button>
		</div>

		<div role="group" aria-label="Garage" class="flex flex-none flex-col gap-segment">
			<MenuItem
				href={resolve('/(app)')}
				label="Garage"
				icon={HouseIcon}
				current={inGarage}
				{open}
			/>
			{#if menu.bikes.length > 0}
				<ul class={cn('flex flex-col gap-segment', open && 'pl-8')}>
					{#each menu.bikes as bike (bike.id)}
						<li>
							<MenuItem
								href={resolve('/(app)/bikes/[id]', { id: bike.id })}
								label={bike.name}
								note={attention(bike)}
								{bike}
								current={currentBike === bike.id}
								{open}
							/>
						</li>
					{/each}
				</ul>
			{/if}
		</div>

		<div class="h-3 flex-none"></div>

		<MenuItem
			href={resolve('/(app)/rides')}
			label="Rides"
			note={menu.toResolve === null ? '' : `${menu.toResolve} to resolve`}
			count={menu.toResolve}
			icon={PathIcon}
			current={inRides}
			{open}
		/>
		<MenuItem
			href={resolve('/(app)/parts')}
			label="Parts"
			icon={PackageIcon}
			current={inParts}
			{open}
		/>

		<div class="flex-1"></div>

		<MenuItem
			href={resolve('/(app)/rides/import')}
			label="Import rides"
			icon={UploadSimpleIcon}
			current={importing}
			{open}
		/>
		<MenuItem
			href={resolve('/(app)/more')}
			label="Settings"
			icon={GearIcon}
			current={inSettings}
			{open}
		/>
	</nav>
</Tooltip.Provider>
