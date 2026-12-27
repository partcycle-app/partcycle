<!-- A day in the setup of a bike as a button that opens what belongs to it. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { CaretDownIcon, WarningCircleIcon } from 'phosphor-svelte';
	import DayWindow from '#lib/components/day/day-window.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { cn } from '#lib/utils.js';

	let {
		text,
		set,
		wrong,
		label,
		class: className,
		...rest
	}: {
		/** What the button says, e.g. "Nov 2". */
		text: string;
		/** Something in the window has to be corrected. */
		wrong: boolean;
		/** Accessible name of the button. */
		label: string;
		class?: string;
		/** The rest is the window's, see there. */
		title: string;
		subtitle: string;
		icon?: Snippet;
		set: boolean;
		onreset: () => void;
		children: Snippet;
	} = $props();
</script>

<DayWindow {set} {...rest}>
	{#snippet trigger(props: Record<string, unknown>, open: boolean)}
		<Button
			{...props}
			variant="ghost"
			aria-label={label}
			class={cn(
				'flex-none gap-1 font-normal text-muted-foreground aria-expanded:bg-raised',
				wrong && 'text-destructive',
				className
			)}
		>
			{#if wrong}
				<WarningCircleIcon aria-hidden="true" class="size-4" />
			{/if}
			<span class={cn(set && !wrong && 'font-medium text-foreground')}>{text}</span>
			<CaretDownIcon aria-hidden="true" class={cn('size-4', open && 'rotate-180')} />
		</Button>
	{/snippet}
</DayWindow>
