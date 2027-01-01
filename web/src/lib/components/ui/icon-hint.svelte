<!-- Names a button that is only an icon, under the mouse. The button still needs its `aria-label`. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { Tooltip } from 'bits-ui';

	let {
		text,
		child: button
	}: {
		text: string;
		/** The button; it takes the props. */
		child: Snippet<[Record<string, unknown>]>;
	} = $props();
</script>

<Tooltip.Provider delayDuration={300}>
	<Tooltip.Root>
		<Tooltip.Trigger>
			{#snippet child({ props })}{@render button(props)}{/snippet}
		</Tooltip.Trigger>
		<Tooltip.Portal>
			<Tooltip.Content
				sideOffset={6}
				class="z-50 rounded-sm bg-foreground px-2.5 py-1 text-small font-medium text-background"
			>
				{text}
			</Tooltip.Content>
		</Tooltip.Portal>
	</Tooltip.Root>
</Tooltip.Provider>
