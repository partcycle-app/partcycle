<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { resolve } from '$app/paths';
	import { CaretRightIcon, PathIcon, PlusIcon, UploadSimpleIcon } from 'phosphor-svelte';
	import WideGarage from '#lib/components/garage/wide-garage.svelte';
	import PageHeader from '#lib/components/app/page-header.svelte';
	import RetiredBikes from '#lib/components/garage/retired-bikes.svelte';
	import BikeDrawing from '#lib/components/bike/bike-drawing.svelte';
	import DueCard from '#lib/components/bike/due-card.svelte';
	import { IntervalsRow, SyncButton } from '#lib/components/intervals/index.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { RemainingValue } from '#lib/components/status/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { attention } from '#lib/menu.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	// Wide screens: the bikes side by side, all parts in one table, a pane.
	const wide = new MediaQuery('min-width: 80rem');
	const bikes = $derived(data.garage.bikes);
	const conflicts = $derived(data.conflicts);
	// Only one job stands out; without anything due they are all plain rows.
	const first = $derived(data.garage.tasks.find((task) => task.status === 'due'));
	const others = $derived(data.garage.tasks.filter((task) => task !== first));
</script>

<svelte:head>
	<title>Garage</title>
</svelte:head>

{#if wide.current && bikes.length > 0}
	<WideGarage {...data} units={data.user.unit_system} />
{:else}
	<main class="mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7 pb-6">
		<PageHeader title="Garage">
			{#snippet actions()}
				{#if bikes.length > 0}
					<SyncButton integration={data.intervals} icon />
					<Button
						href={resolve('/(app)/bikes/new')}
						variant="ghost"
						size="icon"
						aria-label="Add bike"
						class="-mr-2"
					>
						<PlusIcon aria-hidden="true" class="size-6" />
					</Button>
				{/if}
			{/snippet}
		</PageHeader>

		{#if data.garage.tasks.length > 0}
			<section aria-labelledby="attention">
				<h2 id="attention" class="sr-only">Needs attention</h2>
				<div class="segments">
					{#if first !== undefined}
						<DueCard
							id={first.id}
							type={first.type}
							title={first.title}
							why={[first.bikeName, first.value].filter(Boolean).join(', ')}
							action={first.action}
						/>
					{/if}
					{#each others as task (task.ruleId)}
						<a
							href={task.isBike
								? resolve('/(app)/bikes/[id]', { id: task.id })
								: resolve('/(app)/parts/[id]', { id: task.id })}
							class="flex items-center gap-3.5 px-4 py-2.5 hover:bg-raised"
						>
							<PartIcon type={task.type} />
							<span class="min-w-0 flex-1">
								<span class="line-clamp-2 leading-snug font-medium wrap-anywhere">{task.name}</span>
								<span class="block text-small text-muted-foreground">{task.note}</span>
							</span>
							<RemainingValue status={task.status} value={task.value} left={task.left} />
						</a>
					{/each}
				</div>
			</section>
		{/if}

		{#if conflicts.count > 0}
			<a
				href={resolve('/(app)/rides')}
				class="flex min-h-action items-center gap-3.5 rounded-xl bg-raised px-4 py-2 font-medium hover:bg-selected"
			>
				<PathIcon size={24} aria-hidden="true" class="flex-none" />
				<span class="flex-1">
					{conflicts.count === 1
						? 'Same ride twice, pick one'
						: `${String(conflicts.count)}${conflicts.more ? '+' : ''} rides recorded twice`}
				</span>
				<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
			</a>
		{/if}

		{#if bikes.length === 0}
			<section
				aria-labelledby="no-bikes"
				class="flex flex-col gap-6 pt-6 lg:flex-row-reverse lg:items-center lg:gap-10 lg:pt-14"
			>
				<div class="px-4 lg:flex-[1.3] lg:px-0">
					<BikeDrawing drawing="gravel" parts={[]} />
				</div>
				<div class="flex flex-1 flex-col gap-2">
					<h2 id="no-bikes" class="px-1 text-heading leading-tight font-semibold tracking-tight">
						Add your first bike
					</h2>
					<p class="px-1 text-muted-foreground">
						Pick a type and we add the usual parts with sensible limits. Rides count from then on.
					</p>
					<Button href={resolve('/(app)/bikes/new')} size="lg" class="mt-4 lg:self-start">
						<PlusIcon aria-hidden="true" />Add bike
					</Button>
				</div>
			</section>
			<section aria-labelledby="history" class="pt-3 lg:pt-10">
				<h2 id="history" class="px-4 pb-2 text-small font-medium text-muted-foreground">
					Already have a history?
				</h2>
				<div class="segments">
					<a
						href={resolve('/(app)/rides/import')}
						class="flex items-center gap-3.5 px-4 py-2.5 -outline-offset-2 hover:bg-raised"
					>
						<UploadSimpleIcon size={24} aria-hidden="true" class="flex-none" />
						<span class="flex-1">
							<span class="block font-medium">Import Strava export</span>
							<span class="block text-small text-muted-foreground">
								Your bikes and all past rides
							</span>
						</span>
						<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
					</a>
					<IntervalsRow integration={data.intervals} title="Connect Intervals.icu" />
				</div>
			</section>
		{:else}
			<section aria-labelledby="bikes">
				<h2 id="bikes" class="px-4 pt-1.5 pb-2 text-small font-medium text-muted-foreground">
					Bikes
				</h2>
				<ul class="segments">
					{#each bikes as bike (bike.id)}
						<li class="flex overflow-hidden">
							<a
								href={resolve('/(app)/bikes/[id]', { id: bike.id })}
								class="flex min-h-23 min-w-0 flex-1 items-center gap-3.5 px-4 py-2.5 -outline-offset-2 hover:bg-raised"
							>
								<div class="min-w-0 flex-1">
									<p class="line-clamp-2 text-lead leading-snug font-semibold wrap-anywhere">
										{bike.name}
									</p>
									<p class="text-small text-muted-foreground">{bike.distance}</p>
									{#if bike.tracked}
										<p class="text-small">{attention(bike) || 'All good'}</p>
									{/if}
								</div>
								<div class="w-33 flex-none">
									<BikeDrawing drawing={bike.type ?? 'gravel'} parts={bike.drawn} />
								</div>
							</a>
						</li>
					{/each}
				</ul>
			</section>
		{/if}

		<RetiredBikes bikes={data.retired} units={data.user.unit_system} />
	</main>
{/if}
