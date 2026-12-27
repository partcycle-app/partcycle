<!--
  Pushes a rule back that is soon or due, with presets in its unit. Its
  interval stays as it is.
-->
<script lang="ts">
	import { ClockClockwiseIcon } from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import Chips from '#lib/components/ui/chips.svelte';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { Input } from '#lib/components/ui/input/index.js';
	import NoteField from '#lib/components/ui/note-field.svelte';
	import {
		customAmount,
		customUnit,
		deferralBody,
		deferralBudget,
		deferralPresets,
		kindLabel,
		nextDue,
		noteText,
		type PushBackDraft
	} from '#lib/service/service.js';
	import { ruleInterval } from '#lib/service/texts.js';
	import { formatDistance, formatHours, type UnitSystem } from '#lib/shared/format.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import type { Done } from '#lib/shared/undo.js';

	type ServiceRule = components['schemas']['ServiceRule'];

	/** What is typed belongs to the sheet: it stays while the other tab is open. */
	let {
		rule,
		units,
		now,
		note = $bindable(),
		draft = $bindable(),
		ondone
	}: {
		rule: ServiceRule;
		units: UnitSystem;
		now: Date;
		note: string;
		draft: PushBackDraft;
		ondone: (done: Done) => void;
	} = $props();

	const presets = $derived(deferralPresets(rule, units));
	/** The middle preset, or the first allowed. */
	const usual = $derived.by(() => {
		const allowed = presets.findIndex((p, i) => i >= 1 && !p.disabled);
		return allowed === -1 ? presets.findIndex((p) => !p.disabled) : allowed;
	});
	// Another rule starts with its own usual preset.
	const preset = $derived(draft.picked?.rule === rule.id ? draft.picked.preset : usual);

	function pick(chosen: number | 'custom'): void {
		draft.picked = { rule: rule.id, preset: chosen };
	}

	const amount = $derived.by(() => {
		if (preset === 'custom') {
			const n = Number.parseFloat(draft.custom.replace(',', '.'));
			return Number.isFinite(n) && n > 0 ? customAmount(rule.push_back_unit, n, units) : null;
		}
		return presets[preset]?.amount ?? null;
	});
	const budget = $derived(deferralBudget(rule));
	const overBudget = $derived(amount !== null && budget !== null && amount > budget);

	const amountText = $derived.by(() => {
		if (amount === null) {
			return '';
		}
		return preset === 'custom'
			? `${draft.custom.trim()} ${customUnit(rule.push_back_unit, units)}`
			: (presets[preset]?.label ?? '');
	});

	function budgetText(of: ServiceRule, left: number): string {
		switch (of.push_back_unit) {
			case 'distance':
				return formatDistance(left, units);
			case 'moving_time':
				return formatHours(left);
			case 'days':
				return `${String(left)} days`;
		}
	}

	const saving = new Saving();

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		await saving.submit(async () => {
			const done = await push();
			if (typeof done === 'string') {
				return done;
			}
			ondone(done);
			return null;
		});
	}

	async function push(): Promise<Done | string> {
		if (amount === null) {
			return 'Pick how far to push it back.';
		}
		const answer = await ask(
			api.POST('/v1/service-rules/{id}/deferrals', {
				params: { path: { id: rule.id } },
				body: { ...deferralBody(rule, amount), notes: noteText(note) }
			})
		);
		if (!answer.ok) {
			return answer.message;
		}
		const { id } = answer.data;
		const next = nextDue(rule, amount, units, now);
		return {
			message:
				rule.push_back_unit === 'days'
					? `Pushed back to ${next.value}`
					: `Pushed back, ${next.value} left`,
			undo: () => api.DELETE('/v1/service-rule-deferrals/{id}', { params: { path: { id } } })
		};
	}
</script>

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	<div class="flex flex-col gap-2">
		<p class="px-4 text-small font-medium text-muted-foreground">
			Still fine? Push the {kindLabel(rule.kind).toLowerCase()} back by
		</p>
		<Chips
			label="Push back by"
			options={[
				...presets.map((p, i) => ({ value: i, label: p.label, disabled: p.disabled })),
				{ value: 'custom' as const, label: 'Other' }
			]}
			bind:value={() => preset, pick}
		/>
		{#if preset === 'custom'}
			<div class="flex items-center gap-3 pt-1">
				<label for="custom" class="sr-only">
					Push back by, in {customUnit(rule.push_back_unit, units)}
				</label>
				<Input
					id="custom"
					inputmode="decimal"
					bind:value={draft.custom}
					placeholder="0"
					class="w-28 text-center text-lead font-semibold"
				/>
				<span class="text-muted-foreground">{customUnit(rule.push_back_unit, units)}</span>
			</div>
		{/if}
		{#if budget !== null}
			<p class="px-4 text-small text-muted-foreground">
				Brakes can wait half an interval at most, {budgetText(rule, budget)} left.
			</p>
		{/if}
	</div>

	<div class="segments">
		{#if amount !== null && !overBudget}
			{const next = $derived(nextDue(rule, amount, units, now))}
			<p class="flex items-center gap-3.5 px-4 py-2.5">
				<ClockClockwiseIcon size={24} aria-hidden="true" class="flex-none" />
				<span class="flex-1 font-medium">Due again</span>
				<span class="font-semibold">
					{rule.push_back_unit === 'days' ? next.value : `in ${next.value}`}
				</span>
			</p>
		{/if}
		<NoteField bind:value={note} />
	</div>

	{#if saving.failure !== null}
		<FormError message={saving.failure} />
	{/if}

	<div class="flex flex-col gap-2.5">
		<Button type="submit" size="lg" loading={saving.busy} disabled={amount === null || overBudget}>
			{`Push back ${amountText}`.trim()}
		</Button>
		<p class="text-center text-small text-muted-foreground">
			The {kindLabel(rule.kind).toLowerCase()} interval stays at {ruleInterval(rule, units)}
		</p>
	</div>
</form>
