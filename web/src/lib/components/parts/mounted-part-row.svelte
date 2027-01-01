<!--
	A part under "Parts on it": its name over the full width, below it what comes
	up next and what is left. The icon says what it is, so the type is not written.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { CaretRightIcon } from 'phosphor-svelte';
	import { typeLabel } from '#lib/parts/labels.js';
	import type { SubtreeRow } from '#lib/parts/rows.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { RemainingValue } from '#lib/components/status/index.js';
	import { cn, inPlace } from '#lib/utils.js';
	import SetUpLink from './set-up-link.svelte';

	let {
		row,
		onselect,
		onremind
	}: {
		row: SubtreeRow;
		/** Selects the part in place instead of opening its page. */
		onselect?: (id: string) => void;
		/** Opens the form for a reminder in place instead of its sheet. */
		onremind?: (id: string) => void;
	} = $props();

	const bar = $derived(row.status === 'ok' ? 'fill-gauge' : 'fill-primary');
</script>

<li class="flex items-center overflow-hidden">
	<a
		href={resolve('/(app)/parts/[id]', { id: row.id })}
		{...inPlace(
			onselect &&
				(() => {
					onselect(row.id);
				})
		)}
		class={cn(
			'flex min-w-0 flex-1 items-center gap-3.5 self-stretch px-4 py-3 -outline-offset-2 hover:bg-raised desktop:gap-3',
			row.depth > 0 && 'pl-13.5 desktop:pl-12'
		)}
	>
		<PartIcon type={row.type} class="size-6 desktop:size-5" />
		<span class="min-w-0 flex-1">
			<span class="line-clamp-2 leading-snug font-medium wrap-anywhere">{row.name}</span>
			<span class="sr-only">{typeLabel(row.type)}</span>
			<span class="flex flex-wrap items-center justify-between gap-x-3">
				<span class="text-small text-muted-foreground">{row.upNext}</span>
				{#if !row.suggested}
					<RemainingValue status={row.status} value={row.value} left={row.left} bar={false} />
				{/if}
			</span>
			{#if row.left !== null}
				<!-- Decoration, the value says the same. -->
				<svg aria-hidden="true" width="100%" height="6" class="mt-1.5 block">
					<rect width="100%" height="6" rx="3" class="fill-track" />
					<!-- Never empty: a dot stays when nothing is left. -->
					<rect width="6" height="6" rx="3" class={bar} />
					<rect width={`${String(row.left * 100)}%`} height="6" rx="3" class={bar} />
				</svg>
			{/if}
		</span>
		<!-- In the pane the hover says it. -->
		{#if onselect === undefined && !row.suggested}
			<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
		{/if}
	</a>
	{#if row.suggested}
		<SetUpLink
			id={row.id}
			label={`Set up reminder for ${row.name}`}
			onopen={onremind &&
				(() => {
					onremind(row.id);
				})}
			class="mr-1 flex-none"
		/>
	{/if}
</li>
