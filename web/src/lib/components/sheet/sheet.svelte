<!--
	A sheet for a quick action (log service, swap, unmount): a bottom sheet over
	the scrim on phones, a centred panel on wider screens. A modal <dialog>, so
	focus stays inside and Escape closes it.
-->
<script lang="ts">
	import { XIcon } from 'phosphor-svelte';
	import type { Snippet } from 'svelte';
	import { onMount } from 'svelte';
	import Scrollbar from '#lib/components/app/scrollbar.svelte';
	import { Button } from '#lib/components/ui/button/index.js';

	let {
		title,
		subtitle,
		icon,
		label,
		onclose,
		children
	}: {
		/** What the sheet does, e.g. "Log service". */
		title: string;
		/** What it is about, e.g. "Chain B". */
		subtitle?: string;
		icon?: Snippet;
		/** Accessible name, e.g. "Log service for Chain B". */
		label: string;
		onclose: () => void;
		children: Snippet;
	} = $props();

	let dialog: HTMLDialogElement | undefined = $state();

	onMount(() => {
		dialog?.showModal();
		// Focus the sheet itself, not its first button (the close button).
		dialog?.focus();
	});

	function cancel(event: Event): void {
		event.preventDefault();
		onclose();
	}

	// A click on the backdrop lands on the dialog element itself.
	function backdrop(event: MouseEvent): void {
		if (event.target === dialog) {
			onclose();
		}
	}
</script>

<dialog
	bind:this={dialog}
	aria-label={label}
	tabindex="-1"
	oncancel={cancel}
	onclick={backdrop}
	class="m-0 mt-auto max-h-[92dvh] w-full max-w-none scroll-area overflow-y-auto rounded-t-2xl bg-panel p-0 text-foreground outline-none view-transition-sheet backdrop:bg-scrim focus-visible:outline-none sm:m-auto sm:max-w-md sm:rounded-2xl"
>
	<!-- Inside, as the rest of the page is out of reach; it stays while the sheet scrolls. -->
	<div class="sticky top-0 z-10 h-0">
		<Scrollbar target={dialog} class="absolute top-0 right-0" />
	</div>
	<div class="flex flex-col gap-5 px-4 pt-3 pb-6 sm:px-6 sm:pt-5">
		<div
			aria-hidden="true"
			class="h-1 w-8 self-center rounded-full bg-muted-foreground sm:hidden"
		></div>
		<div class="flex items-center gap-3.5 pl-2">
			{@render icon?.()}
			<div class="min-w-0 flex-1">
				<h2 class="text-title leading-tight font-semibold">{title}</h2>
				{#if subtitle !== undefined}
					<p class="truncate text-small text-muted-foreground">{subtitle}</p>
				{/if}
			</div>
			<Button variant="ghost" size="icon" aria-label="Close" onclick={onclose}>
				<XIcon class="size-6" aria-hidden="true" />
			</Button>
		</div>
		{@render children()}
	</div>
</dialog>
