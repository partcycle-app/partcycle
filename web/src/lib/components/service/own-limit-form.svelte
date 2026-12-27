<!-- Sets the user's own wear limit of a part and makes it the active one. -->
<script lang="ts">
	import { untrack } from 'svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import Chips from '#lib/components/ui/chips.svelte';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { Input } from '#lib/components/ui/input/index.js';
	import { formatLimit } from '#lib/service/texts.js';
	import {
		limitChoices,
		limitShortcuts,
		limitText,
		ownLimitText,
		parseLimit,
		undoLimit,
		wornText
	} from '#lib/service/wear-limit.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import type { Done } from '#lib/shared/undo.js';

	let {
		partId,
		wear,
		ridden,
		units,
		now,
		ondone
	}: {
		partId: string;
		wear: components['schemas']['Wear'];
		/** Metres ridden today. */
		ridden: number;
		units: UnitSystem;
		now: Date;
		ondone: (done: Done) => void;
	} = $props();

	const id = $props.id();
	let text = $state(untrack(() => ownLimitText(wear)));
	const limit = $derived(parseLimit(text));
	const unit = $derived(wear.unit === 'percent' ? '%' : 'mm');
	const others = $derived(
		limitChoices(wear, { ridden, units, now })
			.filter((choice) => choice.source !== 'own' && choice.value !== null)
			.map((choice) => `${choice.label} ${choice.value ?? ''}`)
			.join(', ')
	);
	const hint = $derived(limit === null ? '' : wornText(wear, limit, ridden, units));

	const saving = new Saving();

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		await saving.submit(async () => {
			if (limit === null) {
				return 'Enter a number above zero.';
			}
			const path = { id: partId, kind: wear.kind };
			const undo = undoLimit(wear);
			const answer = await ask(
				api.PATCH('/v1/components/{id}/wear-limits/{kind}', {
					params: { path },
					body: { threshold: limit }
				})
			);
			if (!answer.ok) {
				return answer.message;
			}
			ondone({
				message: limitText(answer.data),
				undo: () =>
					api.PATCH('/v1/components/{id}/wear-limits/{kind}', { params: { path }, body: undo })
			});
			return null;
		});
	}
</script>

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	<div class="flex flex-col gap-2">
		<label for={id} class="px-4 text-small font-medium text-muted-foreground">
			Limit, in {unit}
		</label>
		<Input
			{id}
			inputmode="decimal"
			autocomplete="off"
			bind:value={text}
			placeholder="0"
			class="text-center text-figure font-semibold"
		/>
		<Chips
			label="Limit, shortcuts"
			options={limitShortcuts(wear.kind).map((value) => ({ value, label: value }))}
			bind:value={text}
		/>
	</div>
	{#if others !== ''}
		<p class="px-4 text-small text-muted-foreground">{others}</p>
	{/if}
	{#if saving.failure !== null}
		<FormError message={saving.failure} />
	{/if}
	<div class="flex flex-col gap-2.5">
		<Button type="submit" size="lg" loading={saving.busy}>
			{limit === null ? 'Use this limit' : `Use ${formatLimit(wear.kind, limit)}`}
		</Button>
		{#if hint !== ''}
			<p class="text-center text-small text-muted-foreground">{hint}</p>
		{/if}
	</div>
</form>
