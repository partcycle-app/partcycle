<!-- What the last import brought, and what to look at next. -->
<script lang="ts">
	import {
		BicycleIcon,
		CaretRightIcon,
		CheckIcon,
		PathIcon,
		StackIcon,
		WarningIcon
	} from 'phosphor-svelte';
	import { resolve } from '$app/paths';
	import type { reportRows } from '#lib/imports/import.js';

	let {
		rows,
		newBikes,
		conflicts
	}: {
		rows: ReturnType<typeof reportRows>;
		newBikes: number;
		/** Rides that overlap others, to decide on. */
		conflicts: number;
	} = $props();

	const rowIcons = {
		added: CheckIcon,
		there: StackIcon,
		other: PathIcon,
		failed: WarningIcon
	} as const;
</script>

<section aria-labelledby="last-import">
	<h2 id="last-import" class="px-4 pt-1.5 pb-2 text-small font-medium text-muted-foreground">
		Last import
	</h2>
	<div class="segments">
		{#each rows as row (row.kind)}
			{const RowIcon = $derived(rowIcons[row.kind])}
			<div class="flex items-center gap-3.5 px-4 py-2.5">
				<RowIcon size={24} aria-hidden="true" class="flex-none" />
				<div class="min-w-0">
					<p class="font-medium">{row.title}</p>
					<p
						class={[
							'text-small wrap-anywhere whitespace-pre-line',
							row.kind === 'failed' ? 'text-destructive' : 'text-muted-foreground'
						]}
					>
						{row.note}
					</p>
				</div>
			</div>
		{/each}
		{#if newBikes > 0}
			<a
				href={resolve('/(app)')}
				class="flex items-center gap-3.5 px-4 py-2.5 -outline-offset-2 hover:bg-raised"
			>
				<BicycleIcon size={24} aria-hidden="true" class="flex-none" />
				<span class="min-w-0 flex-1 font-medium">
					{newBikes === 1 ? '1 new bike' : `${String(newBikes)} new bikes`} in the garage
				</span>
				<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
			</a>
		{/if}
		{#if conflicts > 0}
			<a
				href={resolve('/(app)/rides')}
				class="flex items-center gap-3.5 px-4 py-2.5 -outline-offset-2 hover:bg-raised"
			>
				<PathIcon size={24} aria-hidden="true" class="flex-none" />
				<span class="min-w-0 flex-1 font-medium">
					{conflicts === 1
						? 'Same ride twice, pick one'
						: `${String(conflicts)} rides recorded twice`}
				</span>
				<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
			</a>
		{/if}
	</div>
</section>
