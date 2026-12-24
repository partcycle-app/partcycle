<!--
  The pane at the right edge of a wide screen. While it is there, the page
  makes room for it (`has-data-pane:`), and opening or closing it moves
  (`data-pane` in layout.css, with `withTransition`).
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLAttributes } from 'svelte/elements';
	import { cn } from '#lib/utils.js';
	import Scrollbar from './scrollbar.svelte';

	let {
		element = $bindable(),
		class: className,
		children,
		...rest
	}: HTMLAttributes<HTMLElement> & {
		element?: HTMLElement | undefined;
		children: Snippet;
	} = $props();
</script>

<aside
	bind:this={element}
	data-pane
	{...rest}
	class={cn(
		'fixed inset-y-0 right-0 flex w-86 scroll-area flex-col overflow-y-auto bg-panel 2xl:w-98',
		className
	)}
>
	{@render children()}
</aside>
{#if element !== undefined}
	<Scrollbar target={element} class="fixed top-0 right-0" />
{/if}
