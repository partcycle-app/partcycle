<!-- Row of a sheet for when it happened: today (now) by default, a picker on request. -->
<script lang="ts">
	import { CalendarBlankIcon } from 'phosphor-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { toLocalInput } from '#lib/service.js';

	/** `null` = now; otherwise a `datetime-local` value. */
	let { value = $bindable() }: { value: string | null } = $props();

	const max = toLocalInput(new Date());
</script>

<div class="flex items-center gap-3.5 py-1 pr-1.5 pl-4">
	<CalendarBlankIcon size={24} aria-hidden="true" class="flex-none" />
	{#if value === null}
		<span class="flex-1 font-medium">Date</span>
		<Button
			variant="ghost"
			class="px-3 font-normal text-muted-foreground"
			aria-label="Date: today. Change"
			onclick={() => (value = max)}
		>
			Today
		</Button>
	{:else}
		<label for="when" class="flex-1 font-medium">Date</label>
		<Input id="when" type="datetime-local" {max} bind:value class="h-touch w-auto px-3" />
	{/if}
</div>
