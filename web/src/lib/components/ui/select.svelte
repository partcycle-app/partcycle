<!-- The device's own select in our look. -->
<script lang="ts">
	import type { HTMLSelectAttributes } from 'svelte/elements';
	import { CaretDownIcon } from 'phosphor-svelte';
	import { cn } from '#lib/utils.js';

	interface Props extends Omit<HTMLSelectAttributes, 'value' | 'class'> {
		value?: string | undefined;
		/** Sizes the field, e.g. `flex-1`. */
		class?: string;
	}

	let { value = $bindable(), class: className, children, ...rest }: Props = $props();
</script>

<span class={cn('relative block', className)}>
	<select
		bind:value
		class="h-touch w-full cursor-pointer appearance-none truncate rounded-lg bg-raised pr-10 pl-4 font-medium hover:bg-selected disabled:cursor-default disabled:opacity-50 desktop:h-dense desktop:pl-3 desktop:text-small"
		{...rest}
	>
		{@render children?.()}
	</select>
	<CaretDownIcon
		size={16}
		weight="bold"
		aria-hidden="true"
		class="pointer-events-none absolute top-1/2 right-3.5 -translate-y-1/2"
	/>
</span>
