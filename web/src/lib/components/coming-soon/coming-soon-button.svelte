<!--
  A button without room for the badge. It can still be focused and pressed, so
  that touch and keyboard learn why nothing happens; a mouse gets a tooltip.
-->
<script lang="ts">
	import type { Component, ComponentProps } from 'svelte';
	import type { PathIcon } from 'phosphor-svelte';
	import { Button, type ButtonSize, type ButtonVariant } from '#lib/components/ui/button/index.js';
	import { showToast } from '#lib/shared/toast.svelte.js';
	import { cn } from '#lib/utils.js';

	let {
		icon: ButtonIcon,
		label,
		variant = 'tonal',
		size = 'default',
		class: className
	}: {
		icon: Component<ComponentProps<typeof PathIcon>>;
		label: string;
		variant?: ButtonVariant;
		/** `icon` shows the icon alone. */
		size?: ButtonSize;
		class?: string;
	} = $props();
</script>

<Button
	{variant}
	{size}
	aria-disabled="true"
	aria-label={`${label}, coming soon`}
	title={`${label}: coming soon`}
	onclick={() => {
		showToast(`${label} is coming soon`);
	}}
	class={cn('opacity-50', className)}
>
	<ButtonIcon
		aria-hidden="true"
		class={size === 'icon' ? 'size-6 desktop:size-5' : undefined}
	/>{#if size !== 'icon'}{label}{/if}
</Button>
