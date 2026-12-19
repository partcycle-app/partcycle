<!-- "When": now by default, a date and time picker on request. -->
<script lang="ts">
	import { CalendarBlankIcon, CaretDownIcon } from 'phosphor-svelte';
	import { toLocalInput } from '#lib/service.js';

	/** `null` = now; otherwise a `datetime-local` value. */
	let { value = $bindable() }: { value: string | null } = $props();

	const max = toLocalInput(new Date());
</script>

<div class="flex min-h-11 items-center justify-between gap-3 text-small">
	{#if value === null}
		<span class="text-muted-foreground">When</span>
		<button
			type="button"
			onclick={() => (value = max)}
			class="inline-flex min-h-11 items-center gap-1.5 rounded-lg border border-dashed border-border-strong px-3 font-semibold hover:bg-accent"
		>
			<CalendarBlankIcon size={16} weight="bold" aria-hidden="true" />Now
			<CaretDownIcon size={16} weight="bold" aria-hidden="true" />
		</button>
	{:else}
		<label for="when" class="text-muted-foreground">When</label>
		<input
			id="when"
			type="datetime-local"
			{max}
			bind:value
			class="min-h-11 rounded-lg border border-border-strong bg-background px-3 font-mono tabular-nums"
		/>
	{/if}
</div>
