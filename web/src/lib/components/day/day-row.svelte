<!-- The row of a form that opens a calendar: what the day is, and the day. -->
<script lang="ts">
	import type { Component } from 'svelte';
	import type { HTMLButtonAttributes } from 'svelte/elements';
	import { CaretDownIcon } from 'phosphor-svelte';
	import { cn } from '#lib/utils.js';

	let {
		label,
		text,
		open,
		empty = false,
		wrong = false,
		describedby,
		icon: Icon,
		...rest
	}: {
		label: string;
		/** The day in words, or what stands for none. */
		text: string;
		open: boolean;
		/** Without a day of its own. */
		empty?: boolean;
		wrong?: boolean;
		/** Id of the text that explains it. */
		describedby?: string;
		icon?: Component<{ size?: number; class?: string; 'aria-hidden'?: 'true' }>;
	} & HTMLButtonAttributes = $props();
</script>

<button
	{...rest}
	type="button"
	aria-label={`${label}: ${text}`}
	aria-describedby={describedby}
	class="flex min-h-[inherit] w-full items-center gap-2 rounded-[inherit] px-4 text-left -outline-offset-2"
>
	{#if Icon !== undefined}
		<Icon size={24} aria-hidden="true" class="mr-1.5 flex-none" />
	{/if}
	<span class="flex-1 font-medium">{label}</span>
	<span class={cn(empty ? 'text-muted-foreground' : 'font-semibold', wrong && 'text-destructive')}>
		{text}
	</span>
	<CaretDownIcon
		aria-hidden="true"
		class={cn('size-4 text-muted-foreground', open && 'rotate-180')}
	/>
</button>
