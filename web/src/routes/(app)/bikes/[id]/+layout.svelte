<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { afterNavigate, goto, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import {
		ArchiveIcon,
		ArrowCounterClockwiseIcon,
		PencilSimpleIcon,
		PlusIcon,
		TrashIcon,
		UploadSimpleIcon
	} from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import PageHeader from '#lib/components/app/page-header.svelte';
	import BikeDrawing from '#lib/components/bike/bike-drawing.svelte';
	import PartSearch from '#lib/components/bike/part-search.svelte';
	import {
		ComingSoonButton,
		ComingSoonMenu,
		ComingSoonSearch
	} from '#lib/components/coming-soon/index.js';
	import DeleteBikeSheet from '#lib/components/sheet/delete-bike-sheet.svelte';
	import EditBikeSheet from '#lib/components/sheet/edit-bike-sheet.svelte';
	import RetireBikeSheet from '#lib/components/sheet/retire-bike-sheet.svelte';
	import { showDone } from '#lib/components/sheet/done.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { formatDistance, formatHours, formatShortDate } from '#lib/format.js';
	import { setPartSearch } from '#lib/part-search.js';
	import type { Done } from '#lib/service.js';
	import { cn } from '#lib/utils.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	const bike = $derived(data.bike);
	const retiredAt = $derived(bike.retired_at ?? null);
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
	// Wide screens have it all in one row, and a table of parts to search.
	const wide = new MediaQuery('min-width: 80rem');
	const current = $derived(
		page.route.id === '/(app)/bikes/[id]/log'
			? 'log'
			: page.route.id === '/(app)/bikes/[id]/rides'
				? 'rides'
				: 'parts'
	);
	const search = $state({ query: '' });
	// Each tab starts without a search.
	afterNavigate(({ from, to }) => {
		if (from?.url.pathname !== to?.url.pathname) {
			search.query = '';
		}
	});
	setPartSearch(search);

	let sheet = $state<'edit' | 'retire' | 'delete' | null>(null);

	async function saved(done: Done): Promise<void> {
		await refreshAll();
		sheet = null;
		showDone(done);
	}

	async function deleted(): Promise<void> {
		const { name } = bike;
		await goto(resolve('/(app)'), { replace: true });
		showDone({ message: `Deleted ${name}` });
	}

	let restoring = $state(false);
	let failure = $state<string | null>(null);

	async function restore(): Promise<void> {
		restoring = true;
		failure = null;
		try {
			const result = await api.POST('/v1/bikes/{id}/restore', {
				params: { path: { id: bike.id } }
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				failure = problem.detail ?? problem.title;
				return;
			}
			await saved({ message: `${result.data.name} is back` });
		} catch {
			failure = offline.detail ?? offline.title;
		} finally {
			restoring = false;
		}
	}

	const tabs = $derived([
		{ label: 'Parts', href: resolve('/(app)/bikes/[id]', { id: bike.id }) },
		{ label: 'Log', href: resolve('/(app)/bikes/[id]/log', { id: bike.id }) },
		{ label: 'Rides', href: resolve('/(app)/bikes/[id]/rides', { id: bike.id }) }
	]);
</script>

{#snippet menuButton()}
	<ComingSoonMenu label={bike.name}>
		<DropdownMenu.Item onSelect={() => (sheet = 'edit')}>
			<PencilSimpleIcon aria-hidden="true" />Edit bike
		</DropdownMenu.Item>
		{#if retiredAt === null}
			<DropdownMenu.Item onSelect={() => (sheet = 'retire')}>
				<ArchiveIcon aria-hidden="true" />Retire bike
			</DropdownMenu.Item>
		{/if}
		<DropdownMenu.Item onSelect={() => (sheet = 'delete')}>
			<TrashIcon aria-hidden="true" />Delete bike
		</DropdownMenu.Item>
	</ComingSoonMenu>
{/snippet}

{#snippet nav()}
	<nav
		aria-label="Bike"
		class="flex gap-segment lg:self-start xl:self-center"
		data-sveltekit-noscroll
	>
		{#each tabs as tab (tab.href)}
			{const active = $derived(page.url.pathname === tab.href)}
			<a
				href={tab.href}
				aria-current={active ? 'page' : undefined}
				class={cn(
					'flex h-touch flex-1 items-center justify-center rounded-sm bg-raised font-medium first:rounded-l-full last:rounded-r-full hover:bg-selected lg:px-7 xl:px-5 desktop:h-dense desktop:text-small',
					active && 'rounded-full bg-foreground font-semibold text-background hover:bg-foreground'
				)}
			>
				{tab.label}
			</a>
		{/each}
	</nav>
{/snippet}

<!--
	Wide screens use the whole width for the table; the pane at the right edge
	keeps its own room as long as it is open.
-->
<main
	class={cn(
		'mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7 pb-6 lg:max-w-6xl lg:px-7 lg:pt-5 desktop:text-small',
		wide.current && 'gap-4 has-data-pane:pr-93 lg:mx-0 lg:max-w-440 2xl:has-data-pane:pr-105'
	)}
>
	{#if wide.current}
		<header
			class="flex min-h-12 flex-wrap items-center gap-x-5 gap-y-2 [view-transition-name:bike-header]"
		>
			<h1 class="text-heading leading-tight font-semibold tracking-tight wrap-anywhere">
				{bike.name}
			</h1>
			<p class="text-muted-foreground" title={note}>{formatDistance(bike.usage.distance, units)}</p>
			{@render nav()}
			{#if current === 'rides'}
				<div class="ml-auto max-w-64 min-w-40 flex-1">
					<ComingSoonSearch label="Search rides" />
				</div>
				<Button href={resolve('/(app)/rides/import')} variant="tonal">
					<UploadSimpleIcon aria-hidden="true" />Import
				</Button>
			{:else}
				<div class="ml-auto max-w-60 min-w-40 flex-1">
					<PartSearch
						label={current === 'log' ? 'Search log' : 'Search parts'}
						bind:value={search.query}
					/>
				</div>
				{#if current === 'parts' && retiredAt === null}
					<ComingSoonButton icon={PlusIcon} label="Add part" />
				{/if}
			{/if}
			{@render menuButton()}
		</header>
	{:else}
		<PageHeader
			title={bike.name}
			back={{ href: resolve('/(app)'), label: 'Garage', phone: true }}
			{note}
		>
			{#snippet actions()}{@render menuButton()}{/snippet}
		</PageHeader>
	{/if}

	{#if !menu.current}
		<div class="mx-auto w-full max-w-67.5">
			<!-- Bikes without a type yet get the gravel outline. -->
			<BikeDrawing drawing={bike.bike_type ?? 'gravel'} parts={data.overview.drawn} />
		</div>
	{/if}

	{#if !wide.current}{@render nav()}{/if}

	{#if retiredAt !== null}
		<div class="flex flex-wrap items-center gap-x-4 gap-y-3 rounded-xl bg-card px-4 py-3.5">
			<p class="min-w-48 flex-1">
				Retired {formatShortDate(new Date(retiredAt), new Date())}. Its rides and distance stay.
			</p>
			<Button variant="tonal" loading={restoring} onclick={() => void restore()}>
				<ArrowCounterClockwiseIcon aria-hidden="true" />Bring back
			</Button>
		</div>
		{#if failure !== null}
			<FormError message={failure} />
		{/if}
	{/if}

	{@render children()}
</main>

{#if sheet === 'edit'}
	<EditBikeSheet {bike} ondone={saved} onclose={() => (sheet = null)} />
{:else if sheet === 'retire'}
	<RetireBikeSheet {bike} ondone={saved} onclose={() => (sheet = null)} />
{:else if sheet === 'delete'}
	<DeleteBikeSheet
		{bike}
		{units}
		ondone={() => void deleted()}
		onretire={() => (sheet = 'retire')}
		onclose={() => (sheet = null)}
	/>
{/if}
