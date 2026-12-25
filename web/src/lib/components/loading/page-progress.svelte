<!--
	Progress of a page change: a bar at the very top while the old page stays
	usable, and after ten seconds a word about the connection. Popovers, so
	both also show above an open sheet.
-->
<script lang="ts">
	import { navigating } from '$app/state';
	import { delayed, slowAfter } from './delayed.svelte.js';
	import LoadingBar from './loading-bar.svelte';

	const busy = delayed(() => navigating.to !== null);
	const slow = delayed(() => navigating.to !== null, slowAfter);

	function show(element: HTMLElement): void {
		element.showPopover();
	}
</script>

{#if busy.current}
	<div
		popover="manual"
		{@attach show}
		class="inset-x-0 top-0 bottom-auto m-0 w-full max-w-none border-0 bg-transparent p-0"
	>
		<LoadingBar />
	</div>
{/if}

{#if slow.current}
	<p
		popover="manual"
		role="status"
		{@attach show}
		class="inset-x-0 top-4 bottom-auto mx-auto my-0 w-fit rounded-lg border-0 bg-foreground px-4.5 py-3 text-small font-medium text-background"
	>
		Still loading. Your connection seems slow.
	</p>
{/if}
