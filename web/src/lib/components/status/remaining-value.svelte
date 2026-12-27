<!--
	What is left, on the right of a row: the value in the shape of its status
	and a bar below. The bar is decoration, the value says the same.
-->
<script lang="ts">
	import type { Status } from '#lib/service/status.js';
	import { cn } from '#lib/utils.js';
	import StatusChip from './status-chip.svelte';

	let {
		status,
		value,
		left = null,
		bar = true,
		class: className
	}: {
		status: Status;
		/** "60 km left", "10 km over" */
		value: string;
		/** Share left, 0 to 1; `null` for no bar. */
		left?: number | null;
		/** Off where the row has a bar of its own. */
		bar?: boolean;
		class?: string;
	} = $props();
</script>

<span class={cn('flex flex-none flex-col items-end gap-1.5', className)}>
	{#if status === 'ok'}
		<!-- What a part without rules has ridden is only information. -->
		<span class={cn('whitespace-nowrap', left === null ? 'text-small' : 'font-semibold')}>
			{value}
		</span>
	{:else}
		<StatusChip {status} label={value} class="text-body desktop:text-small" />
	{/if}
	{#if bar && left !== null}
		<svg aria-hidden="true" width="84" height="6">
			<rect width="84" height="6" rx="3" class="fill-track" />
			<!-- Never empty: a dot stays when nothing is left. -->
			<rect
				width={Math.max(left * 84, 6)}
				height="6"
				rx="3"
				class={status === 'ok' ? 'fill-gauge' : 'fill-primary'}
			/>
		</svg>
	{/if}
</span>
