<!-- Search field of a table; "/" jumps into it, Escape empties it. -->
<script lang="ts">
	import { onMount } from 'svelte';
	import { MagnifyingGlassIcon } from 'phosphor-svelte';
	import Kbd from '#lib/components/ui/kbd.svelte';
	import { hasModifier, isTaken } from '#lib/shared/keys.js';

	let {
		value = $bindable(),
		label = 'Search parts',
		autofocus = false
	}: {
		value: string;
		label?: string;
		/** It was just opened, to type right away. */
		autofocus?: boolean;
	} = $props();

	let input: HTMLInputElement | undefined = $state();

	onMount(() => {
		if (autofocus) {
			input?.focus();
		}
	});

	function jump(event: KeyboardEvent): void {
		if (event.key === '/' && !hasModifier(event) && !isTaken(event)) {
			event.preventDefault();
			input?.focus();
		}
	}

	function leave(event: KeyboardEvent): void {
		if (event.key === 'Escape') {
			event.preventDefault();
			value = '';
			input?.blur();
		} else if (event.key === 'Enter') {
			// On to the results: the arrow keys work there.
			input?.blur();
		}
	}
</script>

<svelte:window onkeydown={jump} />

<label
	class="flex h-touch w-full items-center gap-2.5 rounded-full bg-card px-4 outline-ring focus-within:outline-2 desktop:h-dense"
>
	<MagnifyingGlassIcon size={18} aria-hidden="true" class="flex-none" />
	<input
		bind:this={input}
		bind:value
		onkeydown={leave}
		type="text"
		aria-label={label}
		placeholder={label}
		autocomplete="off"
		class="min-w-0 flex-1 bg-transparent outline-none placeholder:text-muted-foreground"
	/>
	<Kbd class="hidden text-muted-foreground desktop:inline-flex">/</Kbd>
</label>
