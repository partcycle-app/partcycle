<!--
	How far a rule was used up right after a ride: the bar fills towards the
	limit, with what the ride added set apart at its end. Once over, a mark
	shows where the limit was. The number next to it says the ride's part.
-->
<script lang="ts">
	import type { Status } from '#lib/service/status.js';
	import type { RideShare } from '#lib/rides/ride-effects.js';

	let { share, status }: { share: RideShare; status: Status } = $props();

	/** Short rides on long intervals stay visible. */
	const least = 0.015;

	const percent = (part: number): string => `${String(part * 100)}%`;
	const end = $derived(Math.max(share.used, 1));
	const used = $derived(share.used / end);
	const ride = $derived(share.ride === 0 ? 0 : Math.max(share.ride / end, least));
	const start = $derived(Math.max(used - ride, 0));
</script>

<span class="mt-1.5 flex items-center gap-2.5">
	<span class="relative h-1.5 min-w-0 flex-1" aria-hidden="true">
		<svg width="100%" height="6" class="block rounded-full bg-track">
			<rect
				width={percent(start)}
				height="6"
				class={status === 'ok' ? 'fill-gauge/60' : 'fill-primary'}
			/>
			<rect x={percent(start)} width={percent(ride)} height="6" class="fill-foreground" />
		</svg>
		{#if share.used > 1}
			<svg width="100%" height="12" class="absolute inset-x-0 -top-[3px] overflow-visible">
				<rect
					x={percent(1 / end)}
					width="2"
					height="12"
					rx="1"
					stroke-width="3"
					transform="translate(-1 0)"
					class="fill-foreground stroke-card [paint-order:stroke]"
				/>
			</svg>
		{/if}
	</span>
	{#if share.label !== null}
		<span class="min-w-9 flex-none text-right text-small font-medium">
			<span aria-hidden="true">+{share.label}</span>
			<span class="sr-only">This ride used {share.label} of the interval</span>
		</span>
	{/if}
</span>
