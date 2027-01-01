<!-- The tick for a chain that was ridden in the wet. -->
<script lang="ts">
	let { checked = $bindable() }: { checked: boolean } = $props();
</script>

<label class="flex min-h-touch cursor-pointer items-center gap-3 px-4 desktop:min-h-dense">
	<input type="checkbox" bind:checked class="size-5.5 flex-none accent-foreground" />
	Ridden in the wet
</label>
