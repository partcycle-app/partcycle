<!--
	What is due as a filled pill, what is due soon as amber text with a clock.
	A part that is fine gets no mark.
-->
<script lang="ts">
	import { ClockIcon, WarningIcon } from 'phosphor-svelte';
	import type { Status } from '#lib/service/status.js';
	import { cn } from '#lib/utils.js';
	import { statusLabels } from './labels.js';

	let {
		status,
		label = statusLabels[status],
		class: className
	}: {
		status: Status;
		/** Instead of "Due" and "Soon", e.g. "10 km over" or "1 due". */
		label?: string;
		class?: string;
	} = $props();
</script>

{#if status === 'due'}
	<span
		class={cn(
			'inline-flex flex-none items-center gap-1 rounded-full bg-status-due-bg py-px pr-2.25 pl-1.75 text-small font-semibold whitespace-nowrap text-status-due',
			className
		)}
	>
		<WarningIcon size={14} weight="bold" aria-hidden="true" />{label}
	</span>
{:else if status === 'soon'}
	<span
		class={cn(
			'inline-flex flex-none items-center gap-1 text-small font-semibold whitespace-nowrap text-status-soon',
			className
		)}
	>
		<ClockIcon size={16} weight="bold" aria-hidden="true" />{label}
	</span>
{/if}
