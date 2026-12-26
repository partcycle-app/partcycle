<!--
  What belongs to a day, in a small window right at its button, or in a sheet
  on phones. What is picked holds at once.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { Popover } from 'bits-ui';
	import Sheet from '#lib/components/sheet/sheet.svelte';
	import { Button } from '#lib/components/ui/button/index.js';

	let {
		title,
		subtitle,
		icon,
		align = 'start',
		set = false,
		onreset,
		trigger,
		children
	}: {
		title: string;
		subtitle: string;
		icon?: Snippet;
		/** The side of the button that the window lines up with. */
		align?: 'start' | 'end';
		/** Whether there is something to reset. */
		set?: boolean;
		/** Back to the usual; without it there is no such button. */
		onreset?: () => void;
		/** The button; it takes the given attributes. */
		trigger: Snippet<[props: Record<string, unknown>, open: boolean]>;
		children: Snippet;
	} = $props();

	const roomy = new MediaQuery('min-width: 40rem');
	let open = $state(false);
	/** Marks the place of the button. In a modal dialog the window has to be part of it. */
	let place = $state<HTMLElement>();
	const host = $derived(place?.closest('dialog') ?? undefined);

	/** Enter in a field is "Done" here, and does not send the page's form. */
	function onkeydown(event: KeyboardEvent): void {
		if (
			event.key === 'Enter' &&
			!event.ctrlKey &&
			!event.metaKey &&
			event.target instanceof HTMLInputElement
		) {
			event.preventDefault();
			open = false;
		}
	}
</script>

{#snippet content()}
	<div class="flex flex-col gap-3" role="presentation" {onkeydown}>
		{@render children()}
		<div class="flex items-center gap-2">
			{#if onreset !== undefined}
				<Button variant="ghost" class="px-3" disabled={!set} onclick={onreset}>Reset</Button>
			{/if}
			<Button
				variant={roomy.current ? 'tonal' : 'default'}
				class="ml-auto min-w-24"
				onclick={() => {
					open = false;
				}}
			>
				Done
			</Button>
		</div>
	</div>
{/snippet}

<span bind:this={place} hidden></span>
{#if roomy.current}
	<Popover.Root bind:open>
		<Popover.Trigger>
			{#snippet child({ props })}
				{@render trigger(props, open)}
			{/snippet}
		</Popover.Trigger>
		<Popover.Portal to={host}>
			<Popover.Content
				{align}
				strategy="fixed"
				sideOffset={4}
				collisionPadding={12}
				aria-label={`${title}: ${subtitle}`}
				class="z-50 max-h-(--bits-popover-content-available-height) w-80 origin-(--bits-popover-content-transform-origin) scroll-area overflow-y-auto rounded-xl border bg-card p-3.5 text-card-foreground shadow-lg outline-none data-closed:animate-out data-closed:fade-out-0 data-closed:zoom-out-95 data-open:animate-in data-open:fade-in-0 data-open:zoom-in-95 desktop:text-small"
			>
				{@render content()}
			</Popover.Content>
		</Popover.Portal>
	</Popover.Root>
{:else}
	{@render trigger(
		{
			'aria-haspopup': 'dialog',
			'aria-expanded': open,
			onclick: () => {
				open = true;
			}
		},
		open
	)}
	{#if open}
		<Sheet
			{title}
			{subtitle}
			{icon}
			label={`${title}: ${subtitle}`}
			onclose={() => {
				open = false;
			}}
		>
			{@render content()}
		</Sheet>
	{/if}
{/if}
