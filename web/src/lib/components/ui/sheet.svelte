<!--
	A form for a quick action (log service, edit, retire). On phones a bottom
	sheet over the scrim, on tablets a centred panel; both are modal, so focus
	stays inside. Wide screens have it in the pane at the right edge, as every form
	there: the page makes room and stays in use (`has-data-pane:`), so it has to
	be inside <main>. It covers a pane that is open already.
-->
<script lang="ts">
	import { XIcon } from 'phosphor-svelte';
	import type { Snippet } from 'svelte';
	import { onMount, tick } from 'svelte';
	import { wide } from '#lib/shared/wide.js';
	import BackHeader from './back-header.svelte';
	import Kbd from './kbd.svelte';
	import Scrollbar from './scrollbar.svelte';
	import { Button } from '#lib/components/ui/button/index.js';

	let {
		title,
		subtitle,
		icon,
		label,
		submits = 'Save',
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
		/** What Ctrl+Enter does, named at the end of the pane. */
		submits?: string;
		onclose: () => void;
		children: Snippet;
	} = $props();

	let dialog: HTMLDialogElement | undefined = $state();

	/** Lies over another pane, which comes back when this one closes. */
	let covers = $state(false);

	onMount(() => {
		covers = document.querySelector('aside[data-pane]') !== null;
	});

	$effect(() => {
		const shown = dialog;
		if (shown === undefined) {
			return;
		}
		if (wide.current) {
			shown.show();
			// A menu that opened it gives the focus back to its button first.
			void tick().then(() => {
				shown.focus();
			});
		} else {
			shown.showModal();
		}
		// Focus the sheet itself, not its first button (the close button).
		shown.focus();
		return () => {
			shown.close();
		};
	});

	function cancel(event: Event): void {
		event.preventDefault();
		onclose();
	}

	// A click on the backdrop lands on the dialog element itself.
	function backdrop(event: MouseEvent): void {
		if (!wide.current && event.target === dialog) {
			onclose();
		}
	}

	/** Beside the pane, what is clicked may open there, so the form makes way. Sorting does not. */
	function beside(event: MouseEvent): void {
		const { target } = event;
		if (
			wide.current &&
			target instanceof Element &&
			dialog?.contains(target) === false &&
			target.closest('main :is(a, button, [data-part])') !== null &&
			target.closest('th') === null
		) {
			onclose();
		}
	}

	/** The keys of the forms in the pane; a modal dialog has Escape of its own. */
	function onkeydown(event: KeyboardEvent): void {
		if (!wide.current || event.defaultPrevented) {
			return;
		}
		if (event.key === 'Escape') {
			event.preventDefault();
			onclose();
		} else if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
			event.preventDefault();
			dialog?.querySelector<HTMLButtonElement>('form [type=submit]')?.click();
		}
	}
</script>

<svelte:window onclickcapture={beside} {onkeydown} />

<dialog
	bind:this={dialog}
	aria-label={label}
	tabindex="-1"
	oncancel={cancel}
	onclick={backdrop}
	data-pane={wide.current ? '' : undefined}
	class={[
		'scroll-area overflow-y-auto bg-panel p-0 text-foreground outline-none focus-visible:outline-none',
		wide.current
			? 'fixed inset-y-0 right-0 left-auto z-20 m-0 h-dvh max-h-none w-86 max-w-none 2xl:w-98'
			: 'm-0 mt-auto max-h-[92dvh] w-full max-w-none rounded-t-2xl view-transition-sheet backdrop:bg-scrim sm:m-auto sm:max-w-md sm:rounded-2xl'
	]}
>
	<!-- Inside, as the rest of the page is out of reach; it stays while the sheet scrolls. -->
	<div class="sticky top-0 z-10 h-0">
		<Scrollbar target={dialog} class="absolute top-0 right-0" />
	</div>
	{#if wide.current}
		<div class="flex min-h-full flex-col">
			<div class="flex flex-1 flex-col gap-4 p-6 pt-5">
				{#if covers}
					<BackHeader {title} note={subtitle ?? ''} back={onclose} />
				{:else}
					<div class="flex items-start gap-3">
						{@render heading()}
						<Button
							variant="ghost"
							size="icon"
							aria-label="Close"
							class="-mt-1 -mr-2"
							onclick={onclose}
						>
							<XIcon class="size-5" aria-hidden="true" />
						</Button>
					</div>
				{/if}
				{@render children()}
			</div>
			<p
				class="sticky bottom-0 hidden flex-wrap items-center gap-x-3 gap-y-1 bg-panel px-6 py-3 text-small text-muted-foreground desktop:flex"
			>
				<span class="flex items-center gap-1"><Kbd>Esc</Kbd> {covers ? 'Back' : 'Close'}</span>
				<span class="flex items-center gap-1"><Kbd>Ctrl ↵</Kbd> {submits}</span>
			</p>
		</div>
	{:else}
		<div class="flex flex-col gap-5 px-4 pt-3 pb-6 sm:px-6 sm:pt-5">
			<div
				aria-hidden="true"
				class="h-1 w-8 self-center rounded-full bg-muted-foreground sm:hidden"
			></div>
			<div class="flex items-center gap-3.5 pl-2">
				{@render icon?.()}
				{@render heading()}
				<Button variant="ghost" size="icon" aria-label="Close" onclick={onclose}>
					<XIcon class="size-6" aria-hidden="true" />
				</Button>
			</div>
			{@render children()}
		</div>
	{/if}
</dialog>

{#snippet heading()}
	<div class="min-w-0 flex-1">
		<h2 class="text-title leading-tight font-semibold">{title}</h2>
		{#if subtitle !== undefined}
			<p class="truncate text-small text-muted-foreground">{subtitle}</p>
		{/if}
	</div>
{/snippet}
