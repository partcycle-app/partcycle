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
	import type { UnitSystem } from '#lib/format.js';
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
	} from '#lib/rule-card.js';
	import type { Done } from '#lib/service.js';
	import IntervalFields from './interval-fields.svelte';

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

	const fields = untrack(() => kindUnits(rule.kind));
	let texts = $state<OwnTexts>(
		untrack(() => Object.fromEntries(fields.map((unit) => [unit, ownText(rule, unit, units)])))
	);
	const amounts = $derived(readOwn(rule.kind, texts, units));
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

	let saving = $state(false);
	let failure = $state<string | null>(null);

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (saving) {
			return;
		}
		if (amounts === null) {
			failure = intervalProblem;
			return;
		}
		failure = null;
		saving = true;
		const path = { id: rule.id };
		const undo = undoChange(rule);
		try {
			const result = await api.PATCH('/v1/service-rules/{id}', {
				params: { path },
				body: ownIntervals(amounts)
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
	<IntervalFields kind={rule.kind} {units} bind:texts />
	<p class="px-4 text-small text-muted-foreground">
		{#if fields.length > 1}Whichever is reached first counts.{/if}
		{others}
	</p>
	{#if failure !== null}
		<FormError message={failure} />
	{/if}
	<div class="flex flex-col gap-2.5">
		<Button type="submit" size="lg" loading={saving}>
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
