<!-- One part in a list: name, what it is or needs, what is left. It opens the part page. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { CaretRightIcon } from 'phosphor-svelte';
	import type { PartRow } from '#lib/parts/rows.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { RemainingValue } from '#lib/components/status/index.js';
	import { cn, inPlace } from '#lib/utils.js';
	import SetUpLink from './set-up-link.svelte';

	let {
		row,
		icon = false,
		depth = 0,
		onselect,
		onremind
	}: {
		row: PartRow;
		/** With its icon, where no group header above has one. */
		icon?: boolean;
		/** Mounted on the part above it: one step further in. */
		depth?: number;
		/** Selects the part in place instead of opening its page. */
		onselect?: (id: string) => void;
		/** Opens the form for a reminder in place instead of its sheet. */
		onremind?: (id: string) => void;
	} = $props();

	// The bike itself has no part page; its row logs the service right away.
	const href = $derived(
		row.isBike
			? resolve('/(app)/parts/[id]/[action=action]', { id: row.id, action: 'service' }) + '?bike'
			: resolve('/(app)/parts/[id]', { id: row.id })
	);
</script>

<li class="flex min-h-row-dense items-center rounded-xs bg-panel">
	<!-- eslint-disable svelte/no-navigation-without-resolve -- both paths are resolve()d above -->
	<a
		{href}
		{...inPlace(
			onselect &&
				(() => {
					onselect(row.id);
				})
		)}
		class={cn(
			'flex min-w-0 flex-1 items-center gap-3 self-stretch py-1.5 pr-4 pl-13.5 -outline-offset-2 hover:bg-raised',
			icon && 'gap-3.5 pl-4',
			depth > 0 && 'pl-13.5'
		)}
	>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
		{#if icon}<PartIcon type={row.type} />{/if}
		<span class="min-w-0 flex-1">
			<span class="line-clamp-2 leading-snug font-medium wrap-anywhere">{row.name}</span>
			<span class="block text-small text-muted-foreground">{row.note}</span>
		</span>
		{#if !row.suggested}
			<RemainingValue status={row.status} value={row.value} left={row.left} />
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
