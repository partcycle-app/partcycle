<!-- Corrects how a chain was before it was waxed. -->
<script lang="ts">
	import Chips from '#lib/components/ui/chips.svelte';
	import { conditions, type ChainCondition } from '#lib/service/chain-condition.js';
	import WetRow from './wet-row.svelte';

	let {
		condition = $bindable(),
		wet = $bindable()
	}: { condition: ChainCondition | null; wet: boolean } = $props();
</script>

<div class="flex flex-col gap-2">
	<p class="px-4 text-small font-medium text-muted-foreground">How was the chain before?</p>
	<Chips
		label="How was the chain before?"
		options={[
			...conditions.map(({ value, label }) => ({ value, label })),
			{ value: 'unknown' as const, label: 'Not sure' }
		]}
		bind:value={
			() => condition ?? 'unknown',
			(chosen) => {
				condition = chosen === 'unknown' ? null : chosen;
			}
		}
	/>
	<WetRow bind:checked={wet} />
</div>
