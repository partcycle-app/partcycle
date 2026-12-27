<!-- A measured value, typed or stepped from the last one. -->
<script lang="ts">
	import { ArrowSquareOutIcon, MinusIcon, PlusIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import NumberField from '#lib/components/ui/number-field.svelte';
	import { latestMeasurement, stepperOf, stepValue } from '#lib/service/service.js';
	import { formatLimit, formatMeasurement, measurementLabels } from '#lib/service/texts.js';
	import { activeLimit } from '#lib/service/wear-limit.js';
	import { formatShortDate } from '#lib/shared/format.js';

	let {
		measurement,
		wear,
		optional,
		now,
		value = $bindable()
	}: {
		measurement: components['schemas']['MeasurementKind'];
		/** What was measured on the part before. */
		wear: components['schemas']['Wear'][];
		optional: boolean;
		now: Date;
		value: string;
	} = $props();

	const latest = $derived(latestMeasurement(wear, measurement));
	/** The active limit, if it asks for a tool the maker approves. */
	const strict = $derived.by(() => {
		const known = wear.find((entry) => entry.kind === measurement);
		const limit = known === undefined ? undefined : activeLimit(known);
		return limit?.approved_tool === true ? limit : undefined;
	});
	const stepper = $derived(stepperOf(measurement));
	const unit = $derived(measurement === 'chain_elongation' ? '%' : 'mm');
</script>

<div class="flex flex-col gap-2">
	<label for="measured" class="px-4 text-small font-medium text-muted-foreground">
		{measurementLabels[measurement]}{optional ? ' (optional)' : ''}<span class="sr-only">
			, in {unit}
		</span>
	</label>
	<div class="flex items-center gap-2">
		<Button
			variant="tonal"
			size="icon"
			class="size-action! desktop:rounded-full"
			aria-label="Less"
			onclick={() => (value = stepValue(measurement, value, -1, latest?.value ?? null))}
		>
			<MinusIcon aria-hidden="true" />
		</Button>
		<NumberField
			id="measured"
			bind:value
			{unit}
			placeholder={latest === null
				? (0).toFixed(stepper.decimals)
				: latest.value.toFixed(stepper.decimals)}
			class="flex-1"
		/>
		<Button
			variant="tonal"
			size="icon"
			class="size-action! desktop:rounded-full"
			aria-label="More"
			onclick={() => (value = stepValue(measurement, value, 1, latest?.value ?? null))}
		>
			<PlusIcon aria-hidden="true" />
		</Button>
	</div>
	{#if latest !== null}
		<p class="px-4 text-small text-muted-foreground">
			Last {formatMeasurement(measurement, latest.value)}, {formatShortDate(latest.at, now)}
		</p>
	{/if}
	{#if strict !== undefined}
		{const maker = $derived(strict.maker ?? 'the maker')}
		<p class="px-4 text-small text-muted-foreground">
			{maker}'s limit of {formatLimit(measurement, strict.threshold)} only holds with a checker {maker}
			approves.
			{#if strict.source_url !== null}
				<!-- eslint-disable svelte/no-navigation-without-resolve -- another site -->
				<a
					href={strict.source_url}
					rel="external noopener noreferrer"
					target="_blank"
					class="font-medium whitespace-nowrap text-foreground underline underline-offset-3"
				>
					See approved checkers
					<ArrowSquareOutIcon size={14} aria-hidden="true" class="inline align-[-2px]" />
				</a>
				<!-- eslint-enable svelte/no-navigation-without-resolve -->
			{/if}
		</p>
	{/if}
</div>
