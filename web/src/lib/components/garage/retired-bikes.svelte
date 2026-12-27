<!-- Bikes that are gone, at the end of the garage: their rides and history stay. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { CaretRightIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import { formatDistance, formatShortDate, type UnitSystem } from '#lib/shared/format.js';

	let { bikes, units }: { bikes: components['schemas']['Bike'][]; units: UnitSystem } = $props();

	const now = new Date();
	const id = $props.id();

	function note(bike: components['schemas']['Bike']): string {
		const since = bike.retired_at
			? `, retired ${formatShortDate(new Date(bike.retired_at), now)}`
			: '';
		return formatDistance(bike.usage.distance, units) + since;
	}
</script>

{#if bikes.length > 0}
	<section aria-labelledby={id}>
		<h2 {id} class="px-4 pt-1.5 pb-2 text-small font-medium text-muted-foreground">
			Retired bikes
		</h2>
		<ul class="segments">
			{#each bikes as bike (bike.id)}
				<li class="flex overflow-hidden">
					<a
						href={resolve('/(app)/bikes/[id]', { id: bike.id })}
						class="flex min-w-0 flex-1 items-center gap-3.5 px-4 py-2.5 -outline-offset-2 hover:bg-raised"
					>
						<span class="min-w-0 flex-1">
							<span class="line-clamp-2 font-medium wrap-anywhere">{bike.name}</span>
							<span class="block text-small text-muted-foreground">{note(bike)}</span>
						</span>
						<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
					</a>
				</li>
			{/each}
		</ul>
	</section>
{/if}
