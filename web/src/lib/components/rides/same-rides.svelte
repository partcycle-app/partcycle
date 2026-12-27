<!--
  The rides to resolve, oldest first. A long list starts folded: after a big
  import it would push the rides far down.
-->
<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import SameRide from './same-ride.svelte';

	let {
		conflicts,
		bikeName,
		units,
		wide = false
	}: {
		conflicts: components['schemas']['ActivityConflict'][];
		bikeName: (id: string | null | undefined) => string | null;
		units: UnitSystem;
		wide?: boolean;
	} = $props();

	const folded = 3;
	let open = $state(false);
	const shown = $derived(open ? conflicts : conflicts.slice(0, folded));
	const rest = $derived(conflicts.length - shown.length);
</script>

{#each shown as conflict (conflict.id)}
	<SameRide {conflict} bikeName={bikeName(conflict.existing[0]?.bike_id)} {units} {wide} />
{/each}
{#if rest > 0}
	<Button variant="tonal" onclick={() => (open = true)} class="self-start">
		Show {rest} more to resolve
	</Button>
{/if}
