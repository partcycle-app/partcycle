<!--
  Lies over the wear curve and reads it: a line at the closest thing that is
  drawn, and in a box what happened there, unless the page shows `active` itself. A mouse shows it while it is over the curve,
  a finger by tapping or dragging sideways, the arrow keys go from one to the
  next. To assistive technology it is a slider over these places.
-->
<script lang="ts">
	import { formatShortDate } from '#lib/shared/format.js';
	import { hasModifier } from '#lib/shared/keys.js';
	import { nearestStop, type CurveStop } from '#lib/parts/wear-curve.js';

	let {
		stops,
		width,
		height,
		left,
		end,
		bottom,
		metres,
		x,
		y,
		top = () => 4,
		boxed = true,
		active = $bindable(null)
	}: {
		/** By distance. */
		stops: CurveStop[];
		/** The size of the curve, in pixels. */
		width: number;
		height: number;
		/** Where the distance axis starts and ends. */
		left: number;
		end: number;
		/** Where the line ends, above the distances. */
		bottom: number;
		/** The distance at the end of the axis. */
		metres: number;
		x: (metres: number) => number;
		y: (value: number) => number;
		/** Where the line starts. */
		top?: (stop: CurveStop) => number;
		boxed?: boolean;
		/** Index of the stop being read. */
		active?: number | null;
	} = $props();

	/** Room for the box; it is only as wide as its text. */
	const boxWidth = 280;
	const gap = 12;

	let reader = $state<HTMLElement>();
	const stop = $derived(active === null ? undefined : stops[active]);
	/** Where the keys start: the latest measurement. */
	const first = $derived(
		Math.max(
			stops.findLastIndex((s) => s.values.length > 0),
			0
		)
	);
	const current = $derived(active ?? first);
	const at = $derived(stop === undefined ? 0 : x(stop.distance));
	const onLeft = $derived(at + gap + boxWidth > width);

	const text = $derived.by(() => {
		const read = stops[current];
		return read === undefined
			? ''
			: [
					read.title,
					read.bike,
					...read.lines.map((line) =>
						line.at === null ? line.text : `${line.text}, ${formatShortDate(line.at)}`
					)
				]
					.filter(Boolean)
					.join(', ');
	});

	function point(event: PointerEvent & { currentTarget: HTMLElement }): void {
		const px = event.clientX - event.currentTarget.getBoundingClientRect().left;
		active = nearestStop(stops, ((px - left) / (end - left)) * metres);
	}

	function onkeydown(event: KeyboardEvent): void {
		if (hasModifier(event)) {
			return;
		}
		const to = {
			ArrowLeft: current - 1,
			ArrowDown: current - 1,
			ArrowRight: current + 1,
			ArrowUp: current + 1,
			Home: 0,
			End: stops.length - 1
		}[event.key];
		if (to !== undefined) {
			event.preventDefault();
			active = Math.min(Math.max(to, 0), stops.length - 1);
		} else if (event.key === 'Escape' && active !== null) {
			event.preventDefault();
			active = null;
		}
	}
</script>

<!-- A tap elsewhere does not take the focus away on every phone. -->
<svelte:window
	onpointerdown={(event: PointerEvent) => {
		if (event.target instanceof Node && reader?.contains(event.target) !== true) {
			active = null;
		}
	}}
/>

<div
	bind:this={reader}
	role="slider"
	tabindex="0"
	aria-label="Read the diagram"
	aria-valuemin={0}
	aria-valuemax={stops.length - 1}
	aria-valuenow={current}
	aria-valuetext={text}
	class="absolute inset-0 touch-pan-y rounded-sm select-none focus-visible:-outline-offset-2"
	onpointerdown={point}
	onpointermove={point}
	onpointerleave={(event) => {
		// A finger leaves when it lifts; what it picked stays to be read.
		if (event.pointerType === 'mouse') {
			active = null;
		}
	}}
	onfocus={() => {
		active ??= first;
	}}
	onblur={() => {
		active = null;
	}}
	{onkeydown}
>
	{#if stop !== undefined}
		<svg
			{width}
			{height}
			viewBox={`0 0 ${String(width)} ${String(height)}`}
			fill="none"
			aria-hidden="true"
			class="block"
		>
			<path
				d={`M${String(at)} ${String(top(stop))}V${String(bottom)}`}
				stroke-width="1.5"
				class="stroke-foreground"
			/>
			{#each stop.values as value, i (i)}
				<circle
					cx={at}
					cy={y(value)}
					r="7"
					stroke-width="2.5"
					class="fill-foreground stroke-card"
				/>
			{/each}
			{#if boxed}
				<!-- Placed with attributes: styles in the markup are not allowed. -->
				<foreignObject
					x={onLeft ? Math.max(at - gap - boxWidth, 0) : at + gap}
					y="4"
					width={boxWidth}
					height={height - 4}
				>
					<div class={['flex', onLeft && 'justify-end']}>
						<div
							class="max-w-full rounded-lg border bg-popover px-3 py-2 text-caption text-popover-foreground"
						>
							<p class="flex gap-4">
								<span class="flex-none font-semibold">{stop.title}</span>
								{#if stop.bike !== ''}
									<span class="ml-auto truncate text-muted-foreground">{stop.bike}</span>
								{/if}
							</p>
							{#each stop.lines as line, i (i)}
								<p class="mt-0.5 flex gap-4">
									<span class="truncate">{line.text}</span>
									{#if line.at !== null}
										<span class="ml-auto flex-none text-muted-foreground">
											{formatShortDate(line.at)}
										</span>
									{/if}
								</p>
							{/each}
						</div>
					</div>
				</foreignObject>
			{/if}
		</svg>
	{/if}
</div>
