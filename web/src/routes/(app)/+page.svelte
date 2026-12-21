<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		BicycleIcon,
		CaretRightIcon,
		PlusIcon,
		StackIcon,
		UploadSimpleIcon,
		UserIcon
	} from 'phosphor-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { StatusChip, StatusIcon } from '#lib/components/status/index.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const tasks = $derived(data.garage.tasks);
	const bikes = $derived(data.garage.bikes);
	const conflicts = $derived(data.conflicts);
</script>

<svelte:head>
	<title>Garage</title>
</svelte:head>

<main class="mx-auto flex max-w-3xl flex-col gap-4 px-5 pt-11 pb-6">
	<header class="flex items-center justify-between">
		<h1 class="text-heading font-heading tracking-tight">Garage</h1>
		<a
			href={resolve('/(app)/more')}
			aria-label="Account and settings"
			class="flex size-11 items-center justify-center rounded-full border-[1.5px] border-border-strong hover:bg-accent"
		>
			<UserIcon size={20} aria-hidden="true" />
		</a>
	</header>

	{#if conflicts.count > 0}
		<a
			href={resolve('/(app)/rides')}
			class="flex min-h-11 items-center justify-between rounded-lg border border-dashed bg-card p-3 hover:bg-accent"
		>
			<span class="flex items-center gap-2.5 font-semibold">
				<StackIcon size={18} aria-hidden="true" />
				{conflicts.count}{conflicts.more ? '+' : ''}
				{conflicts.count === 1 && !conflicts.more ? 'ride' : 'rides'} to resolve
			</span>
			<CaretRightIcon size={18} class="text-muted-foreground" aria-hidden="true" />
		</a>
	{/if}

	{#if tasks.length > 0}
		<section class="flex flex-col gap-2" aria-labelledby="attention">
			<h2
				id="attention"
				class="font-mono text-label font-medium tracking-[0.08em] text-muted-foreground uppercase"
			>
				Needs attention · {tasks.length}
			</h2>
			<ul class="rounded-lg border bg-card">
				{#each tasks as task (task.ruleId)}
					<li class="border-b last:border-b-0">
						<a
							href={'part' in task.target
								? resolve('/(app)/parts/[id]', { id: task.target.part })
								: resolve('/(app)/bikes/[id]', { id: task.target.bike })}
							class="flex items-center gap-3 p-3 hover:bg-accent"
						>
							<StatusIcon status={task.status} />
							<div class="min-w-0 flex-1">
								<p class="truncate font-semibold">{task.title}</p>
								<p class="text-small text-muted-foreground">
									{[task.bikeName, task.detail].filter(Boolean).join(' · ')}
								</p>
							</div>
							<CaretRightIcon
								size={18}
								class="flex-none text-muted-foreground"
								aria-hidden="true"
							/>
						</a>
					</li>
				{/each}
			</ul>
		</section>
	{/if}

	{#if bikes.length === 0}
		<section class="flex flex-col items-center gap-3 pt-16 text-center" aria-labelledby="no-bikes">
			<div
				class="flex size-22 items-center justify-center rounded-full border border-dashed border-border-strong text-muted-foreground"
			>
				<BicycleIcon size={44} aria-hidden="true" />
			</div>
			<h2 id="no-bikes" class="text-title font-bold">No bikes yet</h2>
			<p class="max-w-sm text-muted-foreground">
				Add a bike and its parts. Rides count from then on, or bring your history first.
			</p>
			<Button href={resolve('/(app)/bikes/new')} size="lg" class="mt-2 w-full max-w-sm">
				<PlusIcon aria-hidden="true" /> Add bike
			</Button>
			<Button
				href={resolve('/(app)/rides/import')}
				variant="outline"
				size="lg"
				class="w-full max-w-sm"
			>
				<UploadSimpleIcon aria-hidden="true" /> Import Strava export
			</Button>
		</section>
	{:else}
		<section class="flex flex-col gap-2" aria-labelledby="bikes">
			<h2
				id="bikes"
				class="font-mono text-label font-medium tracking-[0.08em] text-muted-foreground uppercase"
			>
				Bikes · {bikes.length}
			</h2>
			<ul class="flex flex-col gap-2">
				{#each bikes as bike (bike.id)}
					<li>
						<a
							href={resolve('/(app)/bikes/[id]', { id: bike.id })}
							class="flex items-center gap-3 rounded-lg border bg-card p-3 hover:bg-accent"
						>
							<div
								class="flex h-13 w-18 flex-none items-center justify-center rounded-lg border bg-background text-muted-foreground"
							>
								<BicycleIcon size={32} aria-hidden="true" />
							</div>
							<div class="min-w-0 flex-1">
								<p class="truncate text-lead font-bold">{bike.name}</p>
								<p class="font-mono text-small text-muted-foreground tabular-nums">
									{bike.tasks === 0
										? bike.distance
										: `${bike.distance} · ${String(bike.tasks)} ${bike.tasks === 1 ? 'task' : 'tasks'}`}
								</p>
							</div>
							<StatusChip status={bike.status} />
						</a>
					</li>
				{/each}
			</ul>
		</section>

		<a
			href={resolve('/(app)/bikes/new')}
			aria-label="Add bike"
			class="fixed right-5 bottom-26 flex size-14 items-center justify-center rounded-2xl bg-primary text-primary-foreground shadow-lg hover:bg-primary/80 lg:bottom-8"
		>
			<PlusIcon size={28} aria-hidden="true" />
		</a>
	{/if}
</main>
