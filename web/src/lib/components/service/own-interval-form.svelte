<!--
	Sets the user's own interval of a service rule and makes it the active one.
	A kind that counts in two units has a field for each, whichever is reached
	first counts.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import {
		amountText,
		intervalProblem,
		kindUnits,
		nextText,
		ownIntervals,
		ownText,
		readOwn,
		ruleChoices,
		switchedText,
		undoChange,
		type OwnTexts
	} from '#lib/service/rule-card.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import type { Done } from '#lib/shared/undo.js';
	import IntervalFields from './interval-fields.svelte';

	let {
		rule,
		types,
		units,
		now,
		ondone
	}: {
		rule: components['schemas']['ServiceRule'];
		/** For the units the rule may count in. */
		types: components['schemas']['ComponentTypeEntry'][];
		units: UnitSystem;
		now: Date;
		ondone: (done: Done) => void;
	} = $props();

	const fields = untrack(() => kindUnits(rule.kind, types));
	let texts = $state<OwnTexts>(
		untrack(() => Object.fromEntries(fields.map((unit) => [unit, ownText(rule, unit, units)])))
	);
	const amounts = $derived(readOwn(texts, units));
	const others = $derived(
		ruleChoices(rule, units)
			.filter((choice) => choice.source !== 'own' && choice.value !== null)
			.map((choice) => `${choice.label} ${choice.value ?? ''}`)
			.join(', ')
	);
	/** The interval where it is a single one. */
	const only = $derived.by(() => {
		const set = fields.flatMap((unit) => {
			const amount = amounts?.[unit];
			return amount === undefined ? [] : [{ unit, amount }];
		});
		return set.length === 1 ? set[0] : undefined;
	});

	const saving = new Saving();

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		await saving.submit(async () => {
			if (amounts === null) {
				return intervalProblem;
			}
			const path = { id: rule.id };
			const undo = undoChange(rule);
			const answer = await ask(
				api.PATCH('/v1/service-rules/{id}', { params: { path }, body: ownIntervals(amounts) })
			);
			if (!answer.ok) {
				return answer.message;
			}
			ondone({
				message: switchedText(answer.data, units),
				undo:
					undo === null
						? undefined
						: () => api.PATCH('/v1/service-rules/{id}', { params: { path }, body: undo })
			});
			return null;
		});
	}
</script>

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	<IntervalFields kind={rule.kind} {units} bind:texts />
	<p class="px-4 text-small text-muted-foreground">
		{#if fields.length > 1}Whichever is reached first counts.{/if}
		{others}
	</p>
	{#if saving.failure !== null}
		<FormError message={saving.failure} />
	{/if}
	<div class="flex flex-col gap-2.5">
		<Button type="submit" size="lg" loading={saving.busy}>
			{only === undefined
				? 'Use this interval'
				: `Use ${amountText(only.amount, only.unit, units)}`}
		</Button>
		{#if only !== undefined}
			<p class="text-center text-small text-muted-foreground">
				{nextText(rule, only.amount, only.unit, units, now)}
			</p>
		{/if}
	</div>
</form>
