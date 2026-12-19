<!--
	A sheet for a quick action (log service, swap, unmount): a bottom sheet over
	the scrim on phones, a centred panel on wider screens. A modal <dialog>, so
	focus stays inside and Escape closes it.
-->
<script lang="ts">
	import { XIcon } from 'phosphor-svelte';
	import type { Snippet } from 'svelte';
	import { onMount } from 'svelte';

	let {
		title,
		label,
		onclose,
		children
	}: {
		/** Visible title, e.g. "Log service · Chain B". */
		title: string;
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
	class="m-0 mt-auto max-h-[92dvh] w-full max-w-none overflow-y-auto rounded-t-2xl bg-surface p-0 text-foreground outline-none backdrop:bg-scrim sm:m-auto sm:max-w-md sm:rounded-2xl"
>
	<div class="flex flex-col gap-4.5 px-5 pt-3 pb-8 sm:pt-5">
		<div
			aria-hidden="true"
			class="h-1 w-10 self-center rounded-full bg-border-strong sm:hidden"
		></div>
		<div class="flex items-center justify-between gap-3">
			<h2 class="text-title font-heading tracking-tight">{title}</h2>
			<button
				type="button"
				aria-label="Close"
				onclick={onclose}
				class="-mr-2 flex size-11 flex-none items-center justify-center rounded-lg hover:bg-accent"
			>
				<XIcon size={22} aria-hidden="true" />
			</button>
		</div>
		{@render children()}
	</div>
</dialog>
