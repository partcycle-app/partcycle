<!--
  A large number, centred, with its unit inside the field at the right edge.
  The unit is only seen: the label of the field names it for screen readers.
-->
<script lang="ts">
	import { cn } from '#lib/utils.js';
	import { Input } from './input/index.js';

	let {
		id,
		unit,
		placeholder = '0',
		value = $bindable(),
		class: className
	}: {
		id: string;
		unit: string;
		placeholder?: string;
		value: string | undefined;
		/** Of the whole field, e.g. for its width. */
		class?: string;
	} = $props();
</script>

<div class={cn('relative min-w-0', className)}>
	<!-- As much room on the left as the unit takes on the right, so the number stays in the middle. -->
	<Input
		{id}
		inputmode="decimal"
		autocomplete="off"
		bind:value
		{placeholder}
		class="px-12 text-center text-figure font-semibold"
	/>
	<!-- Clicks go through to the field. -->
	<span
		aria-hidden="true"
		class="pointer-events-none absolute inset-y-0 right-4 flex items-center text-body text-muted-foreground"
	>
		{unit}
	</span>
</div>
