<!-- The toast from showToast(): inverse colours, above the tab bar on mobile. -->
<script lang="ts">
	import { cancelToast, flushToast, toasts } from '#lib/shared/toast.svelte.js';

	// The action (Undo) drops a pending step instead of running it.
	async function act(): Promise<void> {
		const toast = toasts.current;
		if (toast?.action === undefined) {
			return;
		}
		cancelToast(toast.id);
		await toast.action.run();
	}
</script>

<!-- Leaving the app takes the pending step: the rider saw no Undo pressed. -->
<svelte:window onpagehide={flushToast} />

<div
	role="status"
	aria-live="polite"
	class="pointer-events-none fixed inset-x-0 bottom-24 z-40 flex justify-center px-4 lg:bottom-6"
>
	{#if toasts.current !== null}
		<div
			class="pointer-events-auto flex min-h-action w-full max-w-md animate-in items-center gap-3 rounded-lg bg-foreground py-1 pr-1 pl-4.5 font-medium text-background duration-200 fade-in slide-in-from-bottom-3 motion-reduce:slide-in-from-bottom-0"
		>
			<p class="flex-1">{toasts.current.message}</p>
			{#if toasts.current.action !== undefined}
				<button
					type="button"
					onclick={act}
					class="min-h-touch rounded-full px-4 font-semibold hover:bg-background/10 focus-visible:-outline-offset-2 focus-visible:outline-background"
				>
					{toasts.current.action.label}
				</button>
			{/if}
		</div>
	{/if}
</div>
