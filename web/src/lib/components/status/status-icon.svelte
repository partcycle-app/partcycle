<!-- Leading icon of a task: due is filled, soon is not. Nothing for a part that is fine. -->
<script lang="ts">
	import { ClockIcon, WarningIcon } from 'phosphor-svelte';
	import type { Status } from '#lib/service/status.js';
	import { cn } from '#lib/utils.js';
	import { statusLabels } from './labels.js';

	let { status, class: className }: { status: Status; class?: string } = $props();
</script>

{#if status !== 'ok'}
	<span
		role="img"
		aria-label={statusLabels[status]}
		class={cn(
			'flex size-9 flex-none items-center justify-center rounded-full',
			status === 'due' ? 'bg-status-due-bg text-status-due' : 'bg-raised text-status-soon',
			className
		)}
	>
		{#if status === 'due'}
			<WarningIcon size={18} weight="bold" aria-hidden="true" />
		{:else}
			<ClockIcon size={18} weight="bold" aria-hidden="true" />
		{/if}
	</span>
{/if}
