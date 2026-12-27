<!--
  Main menu on wide screens. Open it shows names and counts, closed only icons;
  the icons stay where they are. The bikes belong to Garage: indented below it,
  or in one frame with it when closed. A mouse on the closed menu opens it over the
  page; the button at the top opens it for good, and the page makes room. Only then
  the logo is there and the button on the right: under the mouse it must not move
  away from the click that keeps the menu open.
-->
<script lang="ts">
	import { onDestroy } from 'svelte';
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
	import {
		attention,
		loadMenu,
		readMenuOpen,
		storeMenuOpen,
		type MenuData
	} from '#lib/bikes/menu.js';
	import { cn } from '#lib/utils.js';
	import type { LayoutData } from '../../../routes/(app)/$types';
	import Logo from './logo.svelte';
	import Scrollbar from '#lib/components/ui/scrollbar.svelte';
	import MenuItem from './menu-item.svelte';

	let open = $state(readMenuOpen(localStorage));
	function toggle(): void {
		open = !open;
		storeMenuOpen(localStorage, open);
		// Closed on purpose: it stays closed until the mouse comes back.
		clearTimeout(timer);
		peeking = false;
	}

	/** Open over the page while the mouse is on it. */
	let peeking = $state(false);
	const shown = $derived(open || peeking);
	let timer: ReturnType<typeof setTimeout> | undefined;
	onDestroy(() => {
		clearTimeout(timer);
	});

	// Short waits: passing by doesn't open it, slipping off the edge doesn't close it.
	function peek(event: PointerEvent, next: boolean): void {
		if (event.pointerType !== 'mouse') {
			return;
		}
		clearTimeout(timer);
		timer = setTimeout(
			() => {
				peeking = next && !open;
			},
			next ? 120 : 200
		);
	}

	let nav: HTMLElement | undefined = $state();

	// Not in the layout's load: pages shouldn't wait for the menu, and phones
	// don't show it. New page data means a navigation or a change that was saved.
	let menu = $state.raw<MenuData>({ bikes: [], toResolve: 0 });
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
	<!-- Takes the room; the menu itself can be wider. -->
	<div
		role="presentation"
		onpointerenter={(event) => {
			peek(event, true);
		}}
		onpointerleave={(event) => {
			peek(event, false);
		}}
		class={cn(
			'sticky top-0 z-40 h-dvh flex-none transition-[width] duration-200 ease-out view-transition-still motion-reduce:transition-none',
			open ? 'w-menu' : 'w-menu-closed'
		)}
	>
		<nav
			bind:this={nav}
			aria-label="Main"
			data-peeking={peeking ? '' : undefined}
			class={cn(
				'absolute inset-y-0 left-0 flex scroll-area flex-col gap-segment overflow-x-hidden overflow-y-auto bg-panel px-3 py-4 transition-[width,box-shadow] duration-200 ease-out motion-reduce:transition-none',
				shown ? 'w-menu' : 'w-menu-closed',
				peeking && 'shadow-overlay'
			)}
		>
			<div class="mb-1.5 flex flex-none items-center px-1">
				{#if open}
					<a
						href={resolve('/(app)')}
						class="flex h-10 min-w-0 flex-1 animate-in items-center overflow-hidden rounded-full pl-2.5 duration-200 fade-in"
					>
						<Logo />
					</a>
				{/if}
				<button
					type="button"
					onclick={toggle}
					aria-label={open ? 'Close menu' : 'Open menu'}
					title={open ? 'Close menu' : peeking ? 'Keep menu open' : 'Open menu'}
					class="flex size-10 flex-none items-center justify-center rounded-full hover:bg-raised"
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
					open={shown}
				/>
				{#if menu.bikes.length > 0}
					<ul class={cn('flex flex-col gap-segment', shown && 'pl-8')}>
						{#each menu.bikes as bike (bike.id)}
							<li>
								<MenuItem
									href={resolve('/(app)/bikes/[id]', { id: bike.id })}
									label={bike.name}
									note={attention(bike)}
									{bike}
									current={currentBike === bike.id}
									open={shown}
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
				note={menu.toResolve === 0 ? '' : `${String(menu.toResolve)} to resolve`}
				count={menu.toResolve === 0 ? null : String(menu.toResolve)}
				icon={PathIcon}
				current={inRides}
				open={shown}
			/>
			<MenuItem
				href={resolve('/(app)/parts')}
				label="Parts"
				icon={PackageIcon}
				current={inParts}
				open={shown}
			/>

			<div class="flex-1"></div>

			<MenuItem
				href={resolve('/(app)/rides/import')}
				label="Import rides"
				icon={UploadSimpleIcon}
				current={importing}
				open={shown}
			/>
			<MenuItem
				href={resolve('/(app)/more')}
				label="Settings"
				icon={GearIcon}
				current={inSettings}
				open={shown}
			/>
		</nav>
		<Scrollbar target={nav} class="absolute top-0 right-0" />
	</div>
</Tooltip.Provider>
