<!--
	Sets the user's own interval of a service rule and makes it the active one.
	A kind that counts in two units has a field for each, whichever is reached
	first counts.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import type { UnitSystem } from '#lib/format.js';
	import {
		amountText,
		kindUnits,
		nextText,
		ownIntervals,
		ownText,
		parseOwn,
		ruleChoices,
		shortcuts,
		switchedText,
		undoChange
	} from '#lib/rule-card.js';
	import { customUnit, type Done } from '#lib/service.js';
	import Chips from './chips.svelte';

	type Interval = components['schemas']['Interval'];

	let {
		rule,
		units,
		now,
		ondone
	}: {
		rule: components['schemas']['ServiceRule'];
		units: UnitSystem;
		now: Date;
		ondone: (done: Done) => void;
	} = $props();

	const id = $props.id();
	const fields = untrack(() =>
		kindUnits(rule.kind).map((unit) => ({ unit, start: ownText(rule, unit, units) }))
	);
	const names: Record<Interval, string> = {
		distance: 'Distance',
		moving_time: 'Ride time',
		days: 'Time'
	};
	const texts = $state(Object.fromEntries(fields.map((f) => [f.unit, f.start])));

	const amounts = $derived(
		fields.flatMap(({ unit }) => {
			const amount = parseOwn(texts[unit] ?? '', unit, units);
			return amount === null ? [] : [{ unit, amount }];
		})
	);
	const valid = $derived(amounts.length > 0 && amounts.every((a) => !Number.isNaN(a.amount)));
	const others = $derived(
		ruleChoices(rule, units)
			.filter((choice) => choice.source !== 'own' && choice.value !== null)
			.map((choice) => `${choice.label} ${choice.value ?? ''}`)
			.join(', ')
	);
	const first = $derived(valid && amounts.length === 1 ? amounts[0] : undefined);

	let saving = $state(false);
	let failure = $state<string | null>(null);

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (saving) {
			return;
		}
		if (!valid) {
			failure = 'Enter a number above zero.';
			return;
		}
		failure = null;
		saving = true;
		const path = { id: rule.id };
		const undo = undoChange(rule);
		try {
			const result = await api.PATCH('/v1/service-rules/{id}', {
				params: { path },
				body: ownIntervals(Object.fromEntries(amounts.map((a) => [a.unit, a.amount])))
			});
			if (result.data !== undefined) {
				// Stays locked while the form closes.
				ondone({
					message: switchedText(result.data, units),
					undo:
						undo === null
							? undefined
							: () => api.PATCH('/v1/service-rules/{id}', { params: { path }, body: undo })
				});
				return;
			}
			const problem = problemOf(result);
			failure = problem.detail ?? problem.title;
		} catch {
			failure = offline.detail ?? offline.title;
		}
		saving = false;
	}
</script>

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	{#each fields as { unit, start } (unit)}
		<div class="flex flex-col gap-2">
			<label for={`${id}-${unit}`} class="px-4 text-small font-medium text-muted-foreground">
				{names[unit]}, in {customUnit(unit, units)}
			</label>
			<Input
				id={`${id}-${unit}`}
				inputmode="decimal"
				autocomplete="off"
				bind:value={texts[unit]}
				placeholder={fields.length > 1 ? 'None' : '0'}
				class="text-center text-figure font-semibold"
			/>
			<Chips
				label={`${names[unit]}, shortcuts`}
				options={shortcuts(start, unit).map((text) => ({
					value: text,
					label: unit === 'days' ? amountText(Number(text), unit, units) : text
				}))}
				bind:value={() => texts[unit] ?? '', (text) => (texts[unit] = text)}
			/>
		</div>
	{/each}
	<p class="px-4 text-small text-muted-foreground">
		{#if fields.length > 1}Whichever is reached first counts.{/if}
		{others}
	</p>
	{#if failure !== null}
		<FormError message={failure} />
	{/if}
	<div class="flex flex-col gap-2.5">
		<Button type="submit" size="lg" loading={saving}>
			{first === undefined
				? 'Use this interval'
				: `Use ${amountText(first.amount, first.unit, units)}`}
		</Button>
		{#if first !== undefined}
			<p class="text-center text-small text-muted-foreground">
				{nextText(rule, first.amount, first.unit, units, now)}
			</p>
		{/if}
	</div>
</form>
