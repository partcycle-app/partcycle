<!--
  Wear of a part over the distance ridden: what was measured, the limit, where
  it is reached if it goes on like this, and below on the same axis its
  services and bikes. Without a measurement an example shows under a
  half-transparent layer, with the way to get a real one on it. A pointer or
  the arrow keys read what is drawn, see `CurveReader`.
-->
<script lang="ts">
	import { RulerIcon } from 'phosphor-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatDistance, metresPer, type UnitSystem } from '#lib/shared/format.js';
	import { formatLimit, formatMeasurement } from '#lib/service/texts.js';
	import type { CurvePoint } from '#lib/service/wear-limit.js';
	import { cn, inPlace } from '#lib/utils.js';
	import { curveRange, curveStops, ticks, type WearCurve } from '#lib/parts/wear-curve.js';
	import CurveReader from './curve-reader.svelte';

	let {
		curve,
		units,
		href,
		onmeasure
	}: {
		curve: WearCurve;
		units: UnitSystem;
		/** The form to measure, `null` when the part is gone. */
		href: string | null;
		onmeasure: () => void;
	} = $props();

	// Drawn in real pixels, so text and lines keep their size at every width.
	let width = $state(900);
	/** Room for the labels of the rows and the limits. */
	const left = $derived(
		Math.max(
			60,
			...curve.services.map((service) => service.label.length * 7.5 + 16),
			...[curve.limit, ...curve.otherLimits.map((other) => other.value)].map((limit) =>
				limit === null ? 0 : formatLimit(curve.kind, limit).length * 7.5 + 16
			)
		)
	);
	const right = 12;
	const top = 26;
	const plot = 128;
	const rowHeight = 25;

	const range = $derived(curveRange(curve));
	const stops = $derived(curveStops(curve, units));
	const inner = $derived(Math.max(width - left - right, 100));
	const end = $derived(left + inner);
	const bottom = top + plot;
	const rows = $derived(curve.services.length + (curve.bikes.length > 0 ? 1 : 0));
	const rowsTop = bottom + 14;
	const axis = $derived(rowsTop + rows * rowHeight + 16);
	const height = $derived(axis + 8);

	const x = (metres: number): number => left + (metres / range.distance) * inner;
	const y = (value: number): number =>
		bottom - ((value - range.low) / (range.high - range.low)) * plot;
	const path = (points: CurvePoint[]): string =>
		points
			.map((p, i) => `${i === 0 ? 'M' : 'L'}${x(p.distance).toFixed(1)} ${y(p.value).toFixed(1)}`)
			.join('');

	const line = $derived([...(curve.start === null ? [] : [curve.start]), ...curve.measured]);
	const last = $derived(curve.measured.at(-1));

	/** The dashed part: straight on to the limit, or to the edge if that is further away. */
	const ahead = $derived.by(() => {
		if (last === undefined || curve.forecast === null || curve.limit === null) {
			return null;
		}
		const reached = curve.forecast <= range.distance;
		const share = reached ? 1 : (range.distance - last.distance) / (curve.forecast - last.distance);
		return {
			reached,
			to: {
				distance: Math.min(curve.forecast, range.distance),
				value: last.value + (curve.limit - last.value) * share
			}
		};
	});

	const falls = $derived(
		curve.limit !== null && line[0] !== undefined && curve.limit < line[0].value
	);
	const limitY = $derived(curve.limit === null ? null : y(curve.limit));
	const steps = $derived(
		ticks(range.low, range.high, 3).filter((v) =>
			[limitY, ...curve.otherLimits.map((other) => y(other.value))].every(
				(at) => at === null || Math.abs(y(v) - at) > 15
			)
		)
	);

	const perUnit = $derived(metresPer[units]);
	const distances = $derived(
		ticks(0, range.distance / perUnit, Math.min(Math.max(Math.floor(inner / 120), 2), 6)).map(
			(n) => n * perUnit
		)
	);

	/** Values close together would print over each other; the latest always has its label. */
	const labelled = $derived.by(() => {
		const shown: CurvePoint[] = [];
		for (const point of curve.measured.toReversed()) {
			const next = shown.at(-1);
			if (next === undefined || x(next.distance) - x(point.distance) >= 44) {
				shown.push(point);
			}
		}
		return shown;
	});

	/** Above the point, but not on the limit line it is about to reach. */
	function labelY(point: CurvePoint): number {
		const at = y(point.value);
		return !falls && limitY !== null && at - limitY < 28 ? at + 20 : at - 12;
	}

	/** A text on the curve, by its baseline. */
	interface Name {
		x: number;
		y: number;
		anchor: 'start' | 'end';
	}

	/**
	 * Every limit, the active one first, with a place for its name: above or
	 * below its line, at the right end or else the left, where nothing else is
	 * written or measured. One that has no such place goes without a name.
	 */
	const limits = $derived.by(() => {
		const lines = [
			...(curve.limit === null ? [] : [{ value: curve.limit, label: curve.limitLabel }]),
			...curve.otherLimits
		].map((limit) => ({ ...limit, at: y(limit.value) }));
		// Left, right, top and bottom of what is there already.
		const taken = [
			...[...curve.measured, ...(ahead?.reached === true ? [ahead.to] : [])].map((p) => [
				x(p.distance) - 7,
				x(p.distance) + 7,
				y(p.value) - 7,
				y(p.value) + 7
			]),
			...labelled.map((p) => [
				x(p.distance) - 18,
				x(p.distance) + 18,
				labelY(p) - 9,
				labelY(p) + 2
			]),
			...lines.map(({ at }) => [left, end, at, at])
		];
		return lines.map((limit, i) => {
			const active = i === 0 && curve.limit !== null;
			const long = limit.label.length * 6.5;
			// Others on the side away from the name of the active one.
			const sides = falls === active ? [16, -8] : [-8, 16];
			const places = (['end', 'start'] as const).flatMap((anchor) =>
				sides.map((side): Name & { box: number[] } => {
					const from = anchor === 'end' ? end - long : left + 8;
					const base = limit.at + side;
					return {
						x: anchor === 'end' ? end : from,
						y: base,
						anchor,
						box: [from, from + long, base - 10, base + 3]
					};
				})
			);
			const free = places.find(({ box: [l = 0, r = 0, t = 0, b = 0] }) =>
				taken.every(([l2 = 0, r2 = 0, t2 = 0, b2 = 0]) => r < l2 || r2 < l || b < t2 || b2 < t)
			);
			const name = free ?? (active ? places[0] : undefined);
			if (name !== undefined) {
				taken.push(name.box);
			}
			// The value of the active one is always there.
			const marked = active || limitY === null || Math.abs(limit.at - limitY) >= 14;
			return { ...limit, active, name, text: marked ? formatLimit(curve.kind, limit.value) : '' };
		});
	});

	const nowX = $derived(x(curve.now));
	const nowLeft = $derived(nowX > end - 130);

	const middle = (at: number, half: number): number =>
		Math.min(Math.max(at, left + half), end - half);

	/** A bike's name as far as its bar has room; none in a very short one. */
	function fitting(name: string, room: number): string {
		const letters = Math.floor((room - 16) / 7.5);
		return letters >= name.length ? name : letters < 4 ? '' : `${name.slice(0, letters - 1)}…`;
	}

	const summary = $derived(
		[
			`${curve.label} over the distance ridden`,
			...curve.measured.map(
				(p) => `${formatMeasurement(curve.kind, p.value)} at ${formatDistance(p.distance, units)}`
			),
			curve.limit === null ? '' : `limit ${formatLimit(curve.kind, curve.limit)}`,
			...curve.otherLimits.map((other) => `${formatLimit(curve.kind, other.value)} ${other.label}`)
		]
			.filter(Boolean)
			.join(', ')
	);
</script>

{#snippet measure()}
	{#if href !== null}
		<!-- eslint-disable svelte/no-navigation-without-resolve -- the page resolve()s it -->
		<Button {href} {...inPlace(onmeasure)} variant="tonal">
			<RulerIcon aria-hidden="true" />Measure
		</Button>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
	{/if}
{/snippet}

{#snippet chart()}
	<svg
		{width}
		{height}
		viewBox={`0 0 ${String(width)} ${String(height)}`}
		fill="none"
		role={curve.example ? undefined : 'img'}
		aria-hidden={curve.example ? 'true' : undefined}
		aria-label={curve.example ? undefined : summary}
		class="block text-caption"
	>
		{#each steps as value (value)}
			<path d={`M${String(left)} ${String(y(value))}H${String(end)}`} class="stroke-border" />
			<text x={left - 10} y={y(value) + 4} text-anchor="end" class="fill-muted-foreground">
				{formatMeasurement(curve.kind, value)}
			</text>
		{/each}

		{#each limits.toReversed() as { at, active, text } (at)}
			<path
				d={`M${String(left)} ${String(at)}H${String(end)}`}
				stroke-width={active ? 1.5 : 1}
				class={active ? 'stroke-foreground' : 'stroke-muted-foreground/60'}
			/>
			<text
				x={left - 10}
				y={at + 4}
				text-anchor="end"
				class={active ? 'fill-foreground' : 'fill-muted-foreground'}
			>
				{text}
			</text>
		{/each}

		<path
			d={`M${String(nowX)} 4V${String(axis - 16)}`}
			stroke-dasharray="3 4"
			class="stroke-muted-foreground"
		/>
		<text
			x={nowLeft ? nowX - 8 : nowX + 8}
			y="13"
			text-anchor={nowLeft ? 'end' : 'start'}
			class="fill-foreground"
		>
			{curve.retired ? 'Retired' : 'Now'}, {formatDistance(curve.now, units)}
		</text>

		{#each limits as { at, active, name, label } (at)}
			{#if name !== undefined}
				<!-- The outline keeps it apart from the line of today. -->
				<text
					x={name.x}
					y={name.y}
					text-anchor={name.anchor}
					stroke-width="4"
					class={cn(
						'stroke-card [paint-order:stroke]',
						active ? 'fill-foreground font-medium' : 'fill-muted-foreground'
					)}
				>
					{label}
				</text>
			{/if}
		{/each}

		{#if ahead !== null && last !== undefined}
			<path
				d={path([last, ahead.to])}
				stroke-width="2"
				stroke-dasharray="4 5"
				class="stroke-muted-foreground"
			/>
		{/if}
		<path
			d={path(line)}
			stroke-width="2.5"
			stroke-linejoin="round"
			stroke-linecap="round"
			class="stroke-foreground"
		/>
		{#each curve.measured as point, i (i)}
			<circle
				cx={x(point.distance)}
				cy={y(point.value)}
				r="5"
				stroke-width="2"
				class="fill-foreground stroke-card"
			/>
		{/each}
		<!-- Under the text on an example they would only be in the way. -->
		{#each curve.example ? [] : labelled as point (point.distance)}
			<text
				x={middle(x(point.distance), 18)}
				y={labelY(point)}
				text-anchor="middle"
				class="fill-foreground"
			>
				{formatMeasurement(curve.kind, point.value).split(' ')[0]}
			</text>
		{/each}
		{#if ahead?.reached === true}
			<circle
				cx={x(ahead.to.distance)}
				cy={y(ahead.to.value)}
				r="5"
				stroke-width="2"
				class="fill-card stroke-foreground"
			/>
		{/if}

		{#each curve.services as service, i (service.label)}
			{const rowY = $derived(rowsTop + i * rowHeight + 9)}
			<text x={left - 10} y={rowY + 4} text-anchor="end" class="fill-muted-foreground">
				{service.label}
			</text>
			{#each service.at as { distance }, n (n)}
				<circle cx={x(distance)} cy={rowY} r="5" class="fill-muted-foreground" />
			{/each}
			{#if service.due !== null}
				{const dueX = $derived(x(service.due))}
				{const room = $derived(end - dueX - 12)}
				<circle cx={dueX} cy={rowY} r="6" stroke-width="2" class="fill-primary stroke-card" />
				{#if room > 30}
					<text x={dueX + 12} y={rowY + 4} class="fill-status-soon font-medium">
						{room > 120 ? `due at ${formatDistance(service.due, units)}` : 'due'}
					</text>
				{/if}
			{/if}
		{/each}

		{#if curve.bikes.length > 0}
			{const rowY = $derived(rowsTop + curve.services.length * rowHeight)}
			<text x={left - 10} y={rowY + 14} text-anchor="end" class="fill-muted-foreground">Bike</text>
			{#each curve.bikes as bike, i (i)}
				{const from = $derived(x(bike.from) + 1)}
				{const room = $derived(Math.max(x(bike.to) - x(bike.from) - 2, 1))}
				<rect x={from} y={rowY} width={room} height="20" rx="4" class="fill-raised" />
				<text x={from + 8} y={rowY + 14} class="fill-foreground">
					{fitting(bike.name, room)}
				</text>
			{/each}
		{/if}

		{#each distances as at, i (at)}
			<text
				x={x(at)}
				y={axis + 2}
				text-anchor={i === 0 ? 'start' : x(at) > end - 30 ? 'end' : 'middle'}
				class="fill-muted-foreground"
			>
				{formatDistance(at, units)}
			</text>
		{/each}
	</svg>
{/snippet}

<section aria-labelledby="wear-curve" class="rounded-xl bg-card px-4.5 py-3">
	<header class="flex min-h-touch items-center gap-4 desktop:min-h-dense">
		<h2 id="wear-curve" class="text-lead font-semibold">{curve.label}</h2>
		<p class="min-w-0 flex-1 text-muted-foreground">{curve.example ? 'Example' : curve.note}</p>
		{#if !curve.example}{@render measure()}{/if}
	</header>
	<div bind:clientWidth={width} class="relative mt-1 min-w-0 overflow-hidden">
		{#if curve.example}
			{@render chart()}
			<div class="absolute inset-0 flex flex-col items-center justify-center gap-3 bg-card/80">
				<p class="text-lead font-semibold">Measure to show the diagram</p>
				{@render measure()}
			</div>
		{:else}
			{@render chart()}
			<CurveReader
				{stops}
				{width}
				{height}
				{left}
				{end}
				bottom={axis - 16}
				metres={range.distance}
				{x}
				{y}
			/>
		{/if}
	</div>
</section>
