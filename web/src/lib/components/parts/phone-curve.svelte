<!--
  The wear curve where there is no wide page. The same data as
  `wear-curve.svelte`, laid out for 300 pixels: limits have their value and
  name on the line, below are only today and the end, and what a finger reads
  stands above the curve, not under the finger.
-->
<script lang="ts">
	import { RulerIcon } from 'phosphor-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import {
		curveRange,
		curveStops,
		curveSummary,
		heightAt,
		isFree,
		labelledPoints,
		lineAhead,
		measuredLine,
		readStop,
		restingReadout,
		type Box,
		type CurveStop,
		type WearCurve
	} from '#lib/parts/wear-curve.js';
	import { formatLimit, formatMeasurement } from '#lib/service/texts.js';
	import { guessedLimit, type CurvePoint } from '#lib/service/wear-limit.js';
	import { formatDistance, type UnitSystem } from '#lib/shared/format.js';
	import { cn } from '#lib/utils.js';
	import CurveReader from './curve-reader.svelte';

	let {
		curve: whole,
		units,
		href
	}: {
		curve: WearCurve;
		units: UnitSystem;
		/** The form to measure. */
		href: string;
	} = $props();

	// Drawn in real pixels, so text and lines keep their size at every width.
	let width = $state(348);
	let active = $state<number | null>(null);

	/** Room for the marks at both ends. */
	const left = 6;
	const right = 8;
	const top = 18;
	const plot = $derived(whole.example ? 110 : 164);
	const bottom = $derived(top + plot);
	/** About the width of a letter. */
	const letter = 7.4;

	const range = $derived(curveRange(whole));
	/** With one row of services, as only that is drawn and read. */
	const curve = $derived({
		...whole,
		services: whole.services.slice(0, 1).map((service) => ({
			...service,
			due: service.due !== null && service.due <= range.distance ? service.due : null
		}))
	});
	const service = $derived(curve.services[0]);
	/** One bike says nothing that is not in the title. */
	const bikes = $derived(curve.bikes.length > 1 ? curve.bikes : []);

	const end = $derived(Math.max(width - right, left + 100));
	const servicesY = $derived(bottom + 34);
	const bikesY = $derived(bottom + (service === undefined ? 26 : 46));
	const height = $derived(
		bikes.length > 0 ? bikesY + 26 : service === undefined ? bottom + 26 : servicesY + 8
	);

	const x = (metres: number): number => left + (metres / range.distance) * (end - left);
	const y = (value: number): number =>
		bottom - ((value - range.low) / (range.high - range.low)) * plot;
	const path = (points: CurvePoint[]): string =>
		points
			.map((p, i) => `${i === 0 ? 'M' : 'L'}${x(p.distance).toFixed(1)} ${y(p.value).toFixed(1)}`)
			.join('');
	const middle = (at: number, half: number): number =>
		Math.min(Math.max(at, half), Math.max(width - half, half));

	const line = $derived(measuredLine(curve));
	const last = $derived(curve.measured.at(-1));
	const ahead = $derived(lineAhead(curve, range.distance));
	const drawn = $derived(ahead === null ? line : [...line, ahead.to]);
	const falls = $derived((line[0]?.value ?? 0) > (last?.value ?? 0));

	/** Beside the line, on the side it comes from. */
	const values = $derived(
		labelledPoints(curve.measured, x).map((point) => {
			const text = formatMeasurement(curve.kind, point.value).split(' ')[0] ?? '';
			const half = (text.length * letter) / 2;
			return {
				point,
				text,
				half,
				x: middle(x(point.distance) - (falls ? 0 : half + 2), half),
				y: y(point.value) - 11
			};
		})
	);

	const nowX = $derived(x(curve.now));

	/**
	 * Every limit, the active one first, with its name above the line: at the
	 * left end or else the right, where nothing else is. The name of another
	 * one is left out where it has no room; the card of the limits has it.
	 */
	const limits = $derived.by(() => {
		const taken: Box[] = [
			...values.map((v): Box => [v.x - v.half, v.x + v.half, v.y - 10, v.y + 2]),
			[nowX - 2, nowX + 2, top, bottom],
			// The line itself, as a row of small boxes.
			...Array.from({ length: Math.ceil((end - left) / 8) }, (_, i): Box | null => {
				const at = left + i * 8;
				const metres = ((at - left) / (end - left)) * range.distance;
				const value = metres <= (drawn.at(-1)?.distance ?? 0) ? heightAt(drawn, metres) : null;
				return value === null ? null : [at - 3, at + 3, y(value) - 3, y(value) + 3];
			}).filter((box) => box !== null)
		];
		return [
			...(curve.limit === null ? [] : [{ value: curve.limit, name: curve.limitLabel, main: true }]),
			...curve.otherLimits.map(({ value, name }) => ({ value, name, main: false }))
		].map(({ value, name, main }) => {
			const at = y(value);
			const text = `${formatLimit(curve.kind, value)} ${name}`;
			const long = text.length * letter;
			const place = ([0, width - long] as const)
				.map((from) => ({ from, box: [from, from + long, at - 17, at - 4] satisfies Box }))
				.find(({ box }) => isFree(box, taken));
			const from = place?.from ?? (main ? 0 : null);
			if (from !== null) {
				taken.push([from, from + long, at - 17, at - 4]);
			}
			return { at, main, text, name: from };
		});
	});

	const nowText = $derived(formatDistance(curve.now, units));
	const nowHalf = $derived((nowText.length * letter) / 2);
	const nowAt = $derived(middle(nowX, nowHalf));
	/** The guessed end, if there is room for it next to today. */
	const worn = $derived.by(() => {
		if (ahead?.reached !== true || curve.forecast === null) {
			return null;
		}
		const text = `~${formatDistance(guessedLimit(curve.forecast, units), units)}`;
		const half = (text.length * letter) / 2;
		const at = middle(x(curve.forecast), half);
		return at - half > nowAt + nowHalf + 8 ? { text, at } : null;
	});

	const stops = $derived(curveStops(curve, units));
	const stop = $derived(active === null ? undefined : stops[active]);
	const readout = $derived(
		stop === undefined ? restingReadout(curve, stops) : readStop(curve.kind, stop)
	);
	/** The line of the reader ends on the curve, clear of the names above. */
	const readFrom = ({ distance }: CurveStop): number => {
		const value = heightAt(drawn, distance);
		return value === null ? top : y(value);
	};

	/** A bike's name as far as its bar has room; none in a very short one. */
	function fitting(name: string, room: number): string {
		const letters = Math.floor((room - 16) / 7.5);
		return letters >= name.length ? name : letters < 4 ? '' : `${name.slice(0, letters - 1)}…`;
	}
</script>

{#snippet chart()}
	<svg
		{width}
		{height}
		viewBox={`0 0 ${String(width)} ${String(height)}`}
		fill="none"
		role={curve.example ? undefined : 'img'}
		aria-hidden={curve.example ? 'true' : undefined}
		aria-label={curve.example ? undefined : curveSummary(curve, units)}
		class="block text-caption"
	>
		<path d={`M0 ${String(bottom)}H${String(width)}`} class="stroke-border" />
		<path
			d={`M${String(nowX)} ${String(top - 2)}V${String(bottom)}`}
			stroke-dasharray="3 4"
			class="stroke-muted-foreground"
		/>
		<text x={middle(nowX, 24)} y="12" text-anchor="middle" class="fill-foreground">
			{curve.retired ? 'Retired' : 'Now'}
		</text>

		{#each limits.toReversed() as limit, i (i)}
			<path
				d={`M0 ${String(limit.at)}H${String(width)}`}
				stroke-width={limit.main ? 1.5 : 1}
				class={limit.main ? 'stroke-foreground' : 'stroke-muted-foreground/60'}
			/>
		{/each}
		<!-- The outline keeps texts apart from the lines they are on. -->
		{#each curve.example ? [] : limits as limit, i (i)}
			{#if limit.name !== null}
				<text
					x={limit.name}
					y={limit.at - 7}
					stroke-width="4"
					class={cn(
						'stroke-card [paint-order:stroke]',
						limit.main ? 'fill-foreground font-medium' : 'fill-muted-foreground'
					)}
				>
					{limit.text}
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
		{#each curve.example ? [] : values as value (value.point.distance)}
			<!-- What is read stands above the curve. -->
			{#if stop?.distance !== value.point.distance}
				<text
					x={value.x}
					y={value.y}
					text-anchor="middle"
					stroke-width="4"
					class="fill-foreground stroke-card [paint-order:stroke]"
				>
					{value.text}
				</text>
			{/if}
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

		<g class="fill-muted-foreground">
			<text x="0" y={bottom + 18}>{formatDistance(0, units)}</text>
			<text x={nowAt} y={bottom + 18} text-anchor="middle">{nowText}</text>
			{#if worn !== null}
				<text x={worn.at} y={bottom + 18} text-anchor="middle">{worn.text}</text>
			{/if}
		</g>

		{#if service !== undefined}
			{#each service.at as { distance }, i (i)}
				<circle cx={x(distance)} cy={servicesY} r="4" class="fill-muted-foreground" />
			{/each}
			{#if service.due !== null}
				<circle
					cx={x(service.due)}
					cy={servicesY}
					r="6"
					stroke-width="2"
					class="fill-primary stroke-card"
				/>
			{/if}
		{/if}
		{#each bikes as bike, i (i)}
			{const room = $derived(Math.max(x(bike.to) - x(bike.from) - 2, 1))}
			<rect x={x(bike.from) + 1} y={bikesY} width={room} height="22" rx="4" class="fill-raised" />
			<text x={x(bike.from) + 9} y={bikesY + 15.5} class="fill-foreground">
				{fitting(bike.name, room)}
			</text>
		{/each}
	</svg>
{/snippet}

{#snippet key(text: string, mark: string)}
	<span class="flex items-center gap-1.5">
		<svg aria-hidden="true" width="8" height="8" class={mark}><circle cx="4" cy="4" r="4" /></svg>
		{text}
	</span>
{/snippet}

<section aria-labelledby="wear-curve" class="rounded-xl bg-card px-4 pt-3.5 pb-3">
	<h2 id="wear-curve" class="text-small font-medium text-muted-foreground">{curve.label}</h2>
	{#if curve.example}
		<div bind:clientWidth={width} class="relative mt-1.5 min-w-0 overflow-hidden">
			{@render chart()}
			<div class="absolute inset-0 flex flex-col items-center justify-center gap-3 bg-card/80">
				<p class="text-lead font-semibold">Measure to show the diagram</p>
				<!-- eslint-disable svelte/no-navigation-without-resolve -- the page resolve()s it -->
				<Button {href} variant="tonal"><RulerIcon aria-hidden="true" />Measure</Button>
				<!-- eslint-enable svelte/no-navigation-without-resolve -->
			</div>
		</div>
	{:else}
		<!-- Always two lines, so that nothing moves while reading. -->
		<p class="truncate text-lead font-semibold">{readout.title}</p>
		<p class="truncate text-small text-muted-foreground">{readout.detail || '\u00a0'}</p>
		<div bind:clientWidth={width} class="relative mt-1.5 min-w-0 overflow-hidden">
			{@render chart()}
			<CurveReader
				{stops}
				{width}
				{height}
				{left}
				{end}
				{bottom}
				metres={range.distance}
				{x}
				{y}
				top={readFrom}
				boxed={false}
				bind:active
			/>
		</div>
		{#if service !== undefined && (service.at.length > 0 || service.due !== null)}
			<p class="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-caption text-muted-foreground">
				{#if service.at.length > 0}{@render key(service.done, 'fill-muted-foreground')}{/if}
				{#if service.due !== null}{@render key(`${service.label} due`, 'fill-primary')}{/if}
			</p>
		{/if}
	{/if}
</section>
