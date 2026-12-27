<!-- Row of a sheet for an optional note. -->
<script lang="ts">
	import { NoteIcon } from 'phosphor-svelte';

	let { value = $bindable() }: { value: string } = $props();
</script>

<label
	class="flex cursor-text items-center gap-3.5 px-4 -outline-offset-2 outline-ring focus-within:outline-2"
>
	<NoteIcon size={24} aria-hidden="true" class="flex-none" />
	<span class="font-medium">Note</span>
	<input
		bind:value
		placeholder="Add"
		autocomplete="off"
		class="min-w-0 flex-1 self-stretch bg-transparent text-right outline-none placeholder:text-muted-foreground"
	/>
</label>
