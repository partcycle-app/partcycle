<!-- On or off, saved right away. A `<label>` around the row makes all of it the target. -->
<script lang="ts">
	import type { HTMLButtonAttributes } from 'svelte/elements';
	import { cn } from '#lib/utils.js';

	interface Props extends Omit<HTMLButtonAttributes, 'onchange' | 'class'> {
		checked: boolean;
		onchange: (checked: boolean) => void;
	}

	let { checked, onchange, ...rest }: Props = $props();
</script>

<button
	type="button"
	role="switch"
	aria-checked={checked}
	onclick={() => {
		onchange(!checked);
	}}
	class={cn(
		'flex h-8 w-13 flex-none items-center rounded-full p-1 transition-colors disabled:opacity-50 desktop:h-6 desktop:w-10',
		checked ? 'bg-foreground' : 'bg-track'
	)}
	{...rest}
>
	<span
		class={cn(
			'size-6 rounded-full transition-transform desktop:size-4',
			checked ? 'translate-x-5 bg-background desktop:translate-x-4' : 'bg-border-strong'
		)}
	></span>
</button>
