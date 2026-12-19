<!-- Status chip: icon + label + shape, readable without colour. -->
<script lang="ts">
	import { CheckIcon, ClockIcon, WarningIcon } from 'phosphor-svelte';
	import type { Status } from '#lib/garage.js';
	import { cn } from '#lib/utils.js';
	import { statusLabels } from './labels.js';

	let { status, class: className }: { status: Status; class?: string } = $props();
</script>

<span
	class={cn(
		'inline-flex items-center gap-1 rounded-full border-[1.5px] py-0.5 pr-2.5 pl-2 text-label font-semibold whitespace-nowrap',
		status === 'due' && 'border-status-due-border bg-status-due-bg text-status-due',
		status === 'soon' &&
			'border-dashed border-status-soon-border bg-status-soon-bg text-status-soon',
		status === 'ok' && 'border-status-ok-border bg-status-ok-bg text-status-ok',
		className
	)}
>
	{#if status === 'due'}
		<WarningIcon size={14} weight="bold" aria-hidden="true" />
	{:else if status === 'soon'}
		<ClockIcon size={14} weight="bold" aria-hidden="true" />
	{:else}
		<CheckIcon size={14} weight="bold" aria-hidden="true" />
	{/if}
	{statusLabels[status]}
</span>
