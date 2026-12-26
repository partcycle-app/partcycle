<!-- Sets up a reminder with an interval of the user's own, for a service that has none yet. -->
<script lang="ts">
	import { untrack } from 'svelte';
	import { offline } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { UnitSystem } from '#lib/format.js';
	import {
		intervalProblem,
		kindUnits,
		ownIntervals,
		readOwn,
		type OwnTexts
	} from '#lib/rule-card.js';
	import { kindLabel, type Done } from '#lib/service.js';
	import { setUpRules } from '#lib/suggested-rules.js';
	import Chips from './chips.svelte';
	import IntervalFields from './interval-fields.svelte';

	type ServiceKind = components['schemas']['ServiceKind'];

	let {
		id,
		kinds,
		units,
		ondone
	}: {
		/** The part. */
		id: string;
		/** Services to choose from, at least one. */
		kinds: ServiceKind[];
		units: UnitSystem;
		ondone: (done: Done) => void;
	} = $props();

	let kind = $state(untrack(() => kinds[0] ?? 'check'));
	let texts = $state<OwnTexts>({});
	const amounts = $derived(readOwn(kind, texts, units));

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
		try {
			const done = await setUpRules([{ component_id: id, kind, ...ownIntervals(amounts) }], units);
			if (typeof done !== 'string') {
				// Stays locked while the form closes.
				ondone(done);
				return;
			}
			failure = done;
		} catch {
			failure = offline.detail ?? offline.title;
		}
		saving = false;
	}
</script>

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	<Chips
		label="Service"
		options={kinds.map((value) => ({ value, label: kindLabel(value) }))}
		bind:value={
			() => kind,
			(value) => {
				kind = value;
				texts = {};
				failure = null;
			}
		}
	/>
	{#key kind}
		<IntervalFields {kind} {units} bind:texts />
	{/key}
	<p class="px-4 text-small text-muted-foreground">
		{#if kindUnits(kind).length > 1}Whichever is reached first counts.{/if}
		Counts everything the part has ridden, or from the last service you log.
	</p>
	{#if failure !== null}
		<FormError message={failure} />
	{/if}
	<Button type="submit" size="lg" loading={saving}>Set up reminder</Button>
</form>
