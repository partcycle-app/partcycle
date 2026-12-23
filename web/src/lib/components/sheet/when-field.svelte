<!-- "When": now by default, a date and time picker on request. -->
<script lang="ts">
	import { CalendarBlankIcon, CaretDownIcon } from 'phosphor-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { toLocalInput } from '#lib/service.js';

	/** `null` = now; otherwise a `datetime-local` value. */
	let { value = $bindable() }: { value: string | null } = $props();

	const max = toLocalInput(new Date());
</script>

<div class="segments">
	<div class="flex items-center justify-between gap-3 py-1 pr-2 pl-4">
		{#if value === null}
			<span class="font-medium">When</span>
			<Button variant="ghost" onclick={() => (value = max)}>
				<CalendarBlankIcon aria-hidden="true" />Now
				<CaretDownIcon class="size-4" weight="bold" aria-hidden="true" />
			</Button>
		{:else}
			<label for="when" class="font-medium">When</label>
			<Input id="when" type="datetime-local" {max} bind:value class="w-auto" />
		{/if}
	</div>
</div>
