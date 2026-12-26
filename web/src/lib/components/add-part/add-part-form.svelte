<!--
	A new part of a known kind: what it is, where it goes, its reminders. Started
	from a spot on a bike (`place`), the spot is settled: no bike is asked for,
	and spares from stock are offered first.
-->
<script lang="ts">
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import IntervalFields from '#lib/components/sheet/interval-fields.svelte';
	import ModelField from '#lib/components/sheet/model-field.svelte';
	import PlaceFields from '#lib/components/sheet/place-fields.svelte';
	import RadioRow from '#lib/components/sheet/radio-row.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import Switch from '#lib/components/ui/switch.svelte';
	import { formatDistance, type UnitSystem } from '#lib/format.js';
	import {
		findItem,
		mountAt,
		mountPlaces,
		reminderRule,
		remindersFor,
		type AddPartData,
		type MountPlace,
		type PartKind
	} from '#lib/mounting.js';
	import { intervalProblem, type OwnTexts } from '#lib/rule-card.js';
	import { stockFor, type Done } from '#lib/service.js';
	import { parseDistance } from '#lib/setup.js';

	type ServiceKind = components['schemas']['ServiceKind'];

	let {
		data,
		kind,
		place: settled,
		fresh = false,
		model: suggested = '',
		units,
		ondone
	}: {
		data: AddPartData;
		kind: PartKind;
		/** Where it goes when it was started from there. */
		place: MountPlace | null;
		/** Only a new part, even with spares in stock. */
		fresh?: boolean;
		/** Brand and model picked before. */
		model?: string;
		units: UnitSystem;
		ondone: (done: Done, bikeId: string | null) => void;
	} = $props();

	const uid = $props.id();
	const name = $derived(kind.label.toLowerCase());
	const unit = $derived(units === 'imperial' ? 'mi' : 'km');

	const spares = $derived(
		settled === null || fresh ? [] : stockFor({ id: '', type: kind.type }, data.parts)
	);
	/** The spare to mount, `new` for a new part. */
	// svelte-ignore state_referenced_locally
	let source = $state<string | null>(spares[0]?.id ?? 'new');
	const spare = $derived(spares.find((part) => part.id === source) ?? null);

	const places = $derived(
		settled === null ? mountPlaces(kind.type, data.bikes, data.parts, data.types) : []
	);
	let goes = $state<string | null>('stock');
	const place = $derived(settled ?? places.find((option) => option.key === goes) ?? null);

	// svelte-ignore state_referenced_locally
	let model = $state(suggested);
	let ownName = $state('');
	let ridden = $state('');
	let goesTo = $state<'stock' | 'retired'>('stock');
	let when = $state<string | null>(null);

	const item = $derived(findItem(data.catalog, kind.type, model));
	const fallback = $derived(model.trim() === '' ? kind.label : model.trim());
	const subtype = $derived(kind.subtype ?? item?.subtype ?? null);
	const reminders = $derived(
		remindersFor({ type: kind.type, subtype }, data.templates, data.types, units)
	);
	/** The intervals of the reminders that were switched on, as their fields say. */
	const wanted = $state<Partial<Record<ServiceKind, OwnTexts>>>({});
	const rules = $derived(
		reminders.flatMap((reminder) => {
			const texts = wanted[reminder.kind];
			return texts === undefined
				? []
				: [{ kind: reminder.kind, body: reminderRule(reminder, texts, units) }];
		})
	);

	let saving = $state(false);
	let riddenError = $state<string | null>(null);
	/** An attempt to save found an interval missing. */
	let checked = $state(false);
	let failure = $state<string | null>(null);

	// What an attempt got done before it failed, so trying again adds nothing twice.
	let created: { id: string; name: string } | null = null;
	const reminded: ServiceKind[] = [];

	async function add(): Promise<{ id: string; name: string } | string> {
		if (created === null) {
			const result = await api.POST('/v1/components', {
				body: {
					type: kind.type,
					subtype,
					name: ownName.trim() === '' ? fallback : ownName.trim(),
					brand: item === null || item.generic ? null : item.brand,
					model: item?.model ?? (model.trim() === '' ? null : model.trim()),
					catalog_item_id: item?.id ?? null,
					initial_distance: parseDistance(ridden, units) ?? 0
				}
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				return problem.detail ?? problem.title;
			}
			created = { id: result.data.id, name: result.data.name };
		}
		for (const { kind: service, body } of rules) {
			if (body === null || reminded.includes(service)) {
				continue;
			}
			const result = await api.POST('/v1/service-rules', {
				body: { component_id: created.id, ...body }
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				return problem.detail ?? problem.title;
			}
			reminded.push(service);
		}
		return created;
	}

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		riddenError =
			spare === null && parseDistance(ridden, units) === null
				? `Enter a distance in ${unit}, or leave it empty.`
				: null;
		checked = true;
		if (riddenError !== null || (spare === null && rules.some((rule) => rule.body === null))) {
			return;
		}
		failure = null;
		saving = true;
		try {
			const at = (place === null || when === null ? new Date() : new Date(when)).toISOString();
			const part = spare ?? (await add());
			if (typeof part === 'string') {
				failure = part;
			} else {
				if (place !== null) {
					failure = await mountAt(part.id, place, at, goesTo === 'retired');
				}
				if (failure === null) {
					// Stays locked while the form closes and the page behind it loads.
					ondone(
						{
							part: part.id,
							message:
								place === null
									? `${part.name} is in stock`
									: `${part.name} mounted on ${place.bike.name}`
						},
						place?.bike.id ?? null
					);
					return;
				}
			}
		} catch {
			failure = offline.detail ?? offline.title;
		}
		saving = false;
	}

	const heading = 'mb-2 px-4 text-small font-medium text-muted-foreground';
	const row =
		'flex items-center gap-3 px-4 py-2 -outline-offset-2 outline-ring focus-within:outline-2';
	const input =
		'block w-full bg-transparent font-medium outline-none placeholder:font-normal placeholder:text-muted-foreground';
</script>

<form onsubmit={save} class="flex flex-1 flex-col gap-5" novalidate>
	{#if spares.length > 0}
		<fieldset>
			<legend class={heading}>Which {name}?</legend>
			<div class="segments">
				{#each spares as part (part.id)}
					<RadioRow
						name="source"
						value={part.id}
						bind:group={source}
						title={part.name}
						note="In stock"
						figure={part.usage.distance === 0 ? 'New' : formatDistance(part.usage.distance, units)}
					/>
				{/each}
				<RadioRow
					name="source"
					value="new"
					bind:group={source}
					title={`New ${name}`}
					note="Not in your parts yet"
				/>
			</div>
		</fieldset>
	{/if}

	{#if spare === null}
		<div>
			<div class="segments">
				<ModelField bind:value={model} catalog={data.catalog} type={kind.type} stacked />
				<label class={row}>
					<span class="min-w-0 flex-1">
						<span class="block text-small text-muted-foreground">Name</span>
						<input
							bind:value={ownName}
							autocomplete="off"
							maxlength="200"
							placeholder={fallback}
							class={input}
						/>
					</span>
				</label>
				<label class={row}>
					<span class="min-w-0 flex-1">
						<span class="block text-small text-muted-foreground">Already ridden</span>
						<input
							bind:value={ridden}
							inputmode="numeric"
							autocomplete="off"
							placeholder="0"
							aria-invalid={riddenError === null ? undefined : true}
							aria-describedby={riddenError === null ? undefined : `${uid}-ridden`}
							class={input}
						/>
					</span>
					<span class="text-muted-foreground">{unit}</span>
				</label>
			</div>
			{#if riddenError !== null}
				<div class="px-4 pt-2"><FormError id={`${uid}-ridden`} message={riddenError} /></div>
			{/if}
		</div>
	{/if}

	{#if settled === null}
		<fieldset>
			<legend class={heading}>Where does it go?</legend>
			<div class="segments">
				<RadioRow name="goes" value="stock" bind:group={goes} title="Stock" note="Mount it later" />
				{#each places as option (option.key)}
					<RadioRow
						name="goes"
						value={option.key}
						bind:group={goes}
						title={option.label}
						note={option.current === null ? `No ${name} yet` : `Replaces ${option.current.name}`}
					/>
				{/each}
			</div>
		</fieldset>
	{/if}

	{#if place !== null}
		<PlaceFields {place} bind:goesTo bind:when />
	{/if}

	{#if spare === null && reminders.length > 0}
		<section aria-labelledby={`${uid}-remind`}>
			<h2 id={`${uid}-remind`} class={heading}>Remind me</h2>
			<div class="segments">
				{#each reminders as reminder (reminder.kind)}
					{const texts = $derived(wanted[reminder.kind])}
					<div class="overflow-hidden">
						<label class="flex cursor-pointer items-center gap-3 px-4 py-2.5 hover:bg-raised">
							<span class="min-w-0 flex-1">
								<span id={`${uid}-${reminder.kind}`} class="block font-medium">
									{reminder.action}
								</span>
								<span class="block text-small text-muted-foreground">{reminder.note}</span>
							</span>
							<Switch
								aria-labelledby={`${uid}-${reminder.kind}`}
								checked={texts !== undefined}
								onchange={(on: boolean) => {
									wanted[reminder.kind] = on ? { ...reminder.texts } : undefined;
								}}
							/>
						</label>
						{#if texts !== undefined}
							<div
								role="group"
								aria-labelledby={`${uid}-${reminder.kind}`}
								class="flex flex-col gap-4 px-4 pt-1 pb-4"
							>
								<IntervalFields
									kind={reminder.kind}
									{units}
									bind:texts={() => texts, (changed) => (wanted[reminder.kind] = changed)}
								/>
								{#if checked && reminderRule(reminder, texts, units) === null}
									<FormError message={intervalProblem} />
								{/if}
							</div>
						{/if}
					</div>
				{/each}
			</div>
		</section>
	{/if}

	{#if failure !== null}
		<FormError message={failure} />
	{/if}
	<Button type="submit" size="lg" loading={saving}>
		{#if place === null}
			Add to stock
		{:else if spare === null}
			Add to {place.bike.name}
		{:else}
			Mount on {place.bike.name}
		{/if}
	</Button>
</form>
