<!-- Round leading icon for task rows: Due filled + warning, Soon dashed + clock. -->
<script lang="ts">
	import { CheckIcon, ClockIcon, WarningIcon } from 'phosphor-svelte';
	import type { Status } from '#lib/garage.js';
	import { cn } from '#lib/utils.js';
	import { statusLabels } from './labels.js';

	let { status, class: className }: { status: Status; class?: string } = $props();
</script>

<span
	role="img"
	aria-label={statusLabels[status]}
	class={cn(
		'flex size-9 flex-none items-center justify-center rounded-full border-[1.5px]',
		status === 'due' && 'border-status-due-border bg-status-due-bg text-status-due',
		status === 'soon' &&
			'border-dashed border-status-soon-border bg-status-soon-bg text-status-soon',
		status === 'ok' && 'border-status-ok-border bg-status-ok-bg text-status-ok',
		className
	)}
>
	{#if status === 'due'}
		<WarningIcon size={18} aria-hidden="true" />
	{:else if status === 'soon'}
		<ClockIcon size={18} aria-hidden="true" />
	{:else}
		<CheckIcon size={18} aria-hidden="true" />
	{/if}
</span>
