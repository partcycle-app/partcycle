<!-- Intervals.icu in the pane beside the settings. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { XIcon } from 'phosphor-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import SidePane from '#lib/components/ui/side-pane.svelte';
	import { hasModifier, isTaken } from '#lib/shared/keys.js';

	let {
		editing = $bindable(),
		children
	}: {
		/** Escape leaves this first, then the pane. */
		editing: boolean;
		children: Snippet;
	} = $props();

	function onkeydown(event: KeyboardEvent): void {
		if (event.key !== 'Escape' || isTaken(event) || hasModifier(event)) {
			return;
		}
		if (editing) {
			editing = false;
		} else {
			void goto(resolve('/(app)/more'), { reset: false });
		}
	}
</script>

<svelte:window {onkeydown} />

<SidePane aria-labelledby="intervals-title" class="gap-4.5 p-6 pt-5 desktop:text-small">
	<header class="flex items-center justify-between gap-3">
		<h2 id="intervals-title" class="text-title font-semibold">Intervals.icu</h2>
		<Button
			href={resolve('/(app)/more')}
			variant="ghost"
			size="icon"
			aria-label="Close"
			class="-mr-2 flex-none"
			data-sveltekit-reset={false}
		>
			<XIcon class="size-5" aria-hidden="true" />
		</Button>
	</header>
	{@render children()}
</SidePane>
