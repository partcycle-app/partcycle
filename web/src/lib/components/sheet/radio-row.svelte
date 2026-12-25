<!-- One choice in a segmented list: ring, title, a note below and a figure at the end. -->
<script lang="ts">
	let {
		name,
		value,
		group = $bindable(),
		title,
		note,
		figure
	}: {
		/** The same for all rows of a list. */
		name: string;
		value: string;
		/** The chosen value. */
		group: string | null;
		title: string;
		note?: string;
		figure?: string;
	} = $props();
</script>

<label
	class="flex cursor-pointer items-center gap-3.5 px-4 py-2.5 -outline-offset-2 outline-ring hover:bg-raised has-focus-visible:outline-2"
>
	<input
		type="radio"
		{name}
		{value}
		bind:group
		class="size-5.5 flex-none appearance-none rounded-full border-2 border-muted-foreground outline-none checked:border-6 checked:border-foreground"
	/>
	<span class="min-w-0 flex-1">
		<span class="line-clamp-2 font-medium wrap-anywhere">{title}</span>
		{#if note !== undefined}
			<span class="block text-small text-muted-foreground">{note}</span>
		{/if}
	</span>
	{#if figure !== undefined}
		<span class="flex-none font-semibold">{figure}</span>
	{/if}
</label>
