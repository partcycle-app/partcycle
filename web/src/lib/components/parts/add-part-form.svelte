<!--
	A new part of a known kind: what it is, where it goes, its reminders. Started
	from a spot on a bike (`place`), the spot is settled: no bike is asked for,
	and spares from stock are offered first. Started from a bike (`bike`), only
	its spots are left to choose from.
-->
<script lang="ts">
	import { PlusIcon, TrashIcon } from 'phosphor-svelte';
	import { tick, type Snippet } from 'svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { ServiceIcon } from '#lib/components/service-icon/index.js';
	import SourceMark from '#lib/components/service/source-mark.svelte';
	import MakeFields from './make-fields.svelte';
	import PlaceFields from './place-fields.svelte';
	import RadioRow from '#lib/components/ui/radio-row.svelte';
	import ReminderForm from '#lib/components/service/reminder-form.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatDistance, type UnitSystem, parseDistance } from '#lib/shared/format.js';
	import {
		firstPlace,
		mountAt,
		mountPlaces,
		type AddPartData,
		type MountPlace,
		type PartKind
	} from '#lib/parts/mounting.js';
	import { findItem, makeFields, type Make } from '#lib/parts/make.js';
	import { makeOf } from '#lib/parts/part-name.js';
	import { keepOffered, templatesFor } from '#lib/service/part-templates.js';
	import {
		reminderKinds,
		reminderRule,
		reminderText,
		type Reminder,
		type ReminderHeader
	} from '#lib/service/reminder.js';
	import { ruleAction } from '#lib/service/status.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import { stockFor } from '#lib/parts/stock.js';
	import type { Done } from '#lib/shared/undo.js';

	type ServiceKind = components['schemas']['ServiceKind'];

	let {
		data,
		kind,
		place: settled,
		bike,
		fresh = false,
		make: suggested = { brand: '', model: '' },
		units,
		reminding = $bindable(false),
		subheader,
		ondone
	}: {
		data: AddPartData;
		kind: PartKind;
		/** Where it goes when it was started from there. */
		place: MountPlace | null;
		/** The bike it goes to, while its spot there is open. */
		bike?: string;
		/** Only a new part, even with spares in stock. */
		fresh?: boolean;
		/** Brand and model picked before. */
		make?: Make;
		units: UnitSystem;
		/** A reminder is being set up, on a page of its own in place of the form. */
		reminding?: boolean;
		/** Title of that page, with the way back. */
		subheader: Snippet<[ReminderHeader]>;
		ondone: (done: Done, bikeId: string | null) => void;
	} = $props();

	const uid = $props.id();
	const name = $derived(kind.label.toLowerCase());
	const unit = $derived(units === 'imperial' ? 'mi' : 'km');

	const spares = $derived(
		(settled === null && bike === undefined) || fresh
			? []
			: stockFor({ id: '', type: kind.type }, data.parts)
	);
	/** The spare to mount, `new` for a new part. */
	// svelte-ignore state_referenced_locally
	let source = $state<string | null>(spares[0]?.id ?? 'new');
	const spare = $derived(spares.find((part) => part.id === source) ?? null);

	const places = $derived(
		settled === null
			? mountPlaces(
					kind.type,
					bike === undefined ? data.bikes : data.bikes.filter(({ id }) => id === bike),
					data.parts,
					data.types
				)
			: []
	);
	// svelte-ignore state_referenced_locally
	let goes = $state<string | null>(
		bike === undefined ? 'stock' : (firstPlace(places)?.key ?? null)
	);
	const place = $derived(settled ?? places.find((option) => option.key === goes) ?? null);

	// svelte-ignore state_referenced_locally
	let make = $state.raw(suggested);
	let ownName = $state('');
	let ridden = $state('');
	let goesTo = $state<'stock' | 'retired'>('stock');
	let when = $state<string | null>(null);

	const item = $derived(findItem(data.catalog, kind.type, make));
	const made = $derived(makeFields(data.catalog, kind.type, make));
	const makeName = $derived(makeOf(made));
	const fallback = $derived(makeName === '' ? kind.label : makeName);
	const newName = $derived(ownName.trim() === '' ? fallback : ownName.trim());
	const subtype = $derived(kind.subtype ?? item?.subtype ?? null);
	const templates = $derived(templatesFor(data.templates, kind.type, item, makeName));
	const kindsNextTo = (others: Reminder[]): ServiceKind[] =>
		reminderKinds(
			{ type: kind.type, subtype },
			data.types,
			others.map((reminder) => reminder.kind)
		);

	let picked = $state.raw<Reminder[]>([]);
	/** The model decides on the subtype, and that on the services; also whose intervals there are. */
	const reminders = $derived(
		picked
			.filter((reminder) => kindsNextTo([]).includes(reminder.kind))
			.map((reminder) => keepOffered(reminder, templates))
	);
	/** The reminder being changed; `null` for a new one. */
	let changing = $state.raw<Reminder | null>(null);
	const others = $derived(reminders.filter((reminder) => reminder !== changing));

	let subpage: HTMLElement | undefined = $state();
	let section: HTMLElement | undefined = $state();

	async function remind(reminder: Reminder | null): Promise<void> {
		changing = reminder;
		reminding = true;
		await tick();
		// The keyboard goes on there, and the page starts at its top.
		subpage?.focus();
		subpage?.scrollIntoView({ block: 'end' });
	}

	async function closeReminder(): Promise<void> {
		reminding = false;
		await tick();
		section?.focus();
	}

	function setReminder(reminder: Reminder): null {
		picked =
			changing === null
				? [...reminders, reminder]
				: reminders.map((r) => (r === changing ? reminder : r));
		void closeReminder();
		return null;
	}

	const saving = new Saving();
	let riddenError = $state<string | null>(null);

	/** The new part with its reminders and its place, all or nothing. */
	async function add(to: MountPlace | null, at: string): Promise<{ id: string } | string> {
		const answer = await ask(
			api.POST('/v1/components', {
				body: {
					type: kind.type,
					subtype,
					name: newName,
					...made,
					initial_distance: parseDistance(ridden, units) ?? 0,
					rules: reminders.flatMap((reminder) => reminderRule(reminder, templates, units) ?? []),
					...(to === null
						? {}
						: to.current === null
							? { mount: { parent_id: to.parent, slot: to.slot, mounted_at: at } }
							: {
									replaces: { component_id: to.current.id, at, retire: goesTo === 'retired' }
								})
				}
			})
		);
		return answer.ok ? answer.data : answer.message;
	}

	/** Mounts the spare that was picked. */
	async function mountSpare(
		part: { id: string },
		to: MountPlace | null,
		at: string
	): Promise<{ id: string } | string> {
		return (to === null ? null : await mountAt(part.id, to, at, goesTo === 'retired')) ?? part;
	}

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		riddenError =
			spare === null && parseDistance(ridden, units) === null
				? `Enter a distance in ${unit}, or leave it empty.`
				: null;
		if (riddenError !== null) {
			return;
		}
		const to = place;
		await saving.submit(async () => {
			const at = (to === null || when === null ? new Date() : new Date(when)).toISOString();
			const called = spare?.name ?? newName;
			const part = await (spare === null ? add(to, at) : mountSpare(spare, to, at));
			if (typeof part === 'string') {
				return part;
			}
			ondone(
				{
					part: part.id,
					message: to === null ? `${called} is in stock` : `${called} mounted on ${to.bike.name}`
				},
				to?.bike.id ?? null
			);
			return null;
		});
	}

	const heading = 'mb-2 px-4 text-small font-medium text-muted-foreground';
	const row =
		'flex items-center gap-3 px-4 py-2 -outline-offset-2 outline-ring focus-within:outline-2';
	const input =
		'block w-full bg-transparent font-medium outline-none placeholder:font-normal placeholder:text-muted-foreground';
</script>

<svelte:window
	onkeydowncapture={reminding
		? (event: KeyboardEvent) => {
				if (event.key === 'Escape') {
					// Back to the form, which would close otherwise.
					event.preventDefault();
					void closeReminder();
				}
			}
		: undefined}
/>

{#if reminding}
	<div bind:this={subpage} tabindex="-1" class="flex flex-col gap-4 outline-none">
		{@render subheader({
			title: changing === null ? 'Add reminder' : 'Change reminder',
			note: newName,
			back: () => void closeReminder()
		})}
		<ReminderForm
			kinds={kindsNextTo(others)}
			{templates}
			types={data.types}
			{units}
			start={changing}
			label={changing === null ? 'Add reminder' : 'Change reminder'}
			save={setReminder}
		/>
	</div>
{/if}

<form onsubmit={save} class="flex flex-1 flex-col gap-5" hidden={reminding} novalidate>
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
				<MakeFields
					bind:make
					catalog={data.catalog}
					type={kind.type}
					bikeType={place?.bike.type ?? null}
					look="stacked"
				/>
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
				{#if bike === undefined}
					<RadioRow
						name="goes"
						value="stock"
						bind:group={goes}
						title="Stock"
						note="Mount it later"
					/>
				{/if}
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

	{#if spare === null && kindsNextTo([]).length > 0}
		<section
			bind:this={section}
			tabindex="-1"
			aria-labelledby={`${uid}-remind`}
			class="outline-none"
		>
			<h2 id={`${uid}-remind`} class={heading}>Remind me</h2>
			<div class="segments">
				{#each reminders as reminder (reminder.kind)}
					{const action = $derived(ruleAction(reminder.kind))}
					<div class="flex items-center overflow-hidden pr-1">
						<button
							type="button"
							class="flex min-w-0 flex-1 cursor-pointer items-center gap-3 px-4 py-2.5 text-left -outline-offset-2 hover:bg-raised"
							onclick={() => void remind(reminder)}
						>
							<ServiceIcon kind={reminder.kind} />
							<span class="min-w-0">
								<span class="block font-medium">{action}</span>
								<span class="block text-small text-muted-foreground">
									<SourceMark source={reminder.source} />
									{reminderText(reminder, templates, units)}
								</span>
							</span>
						</button>
						<Button
							variant="ghost"
							size="icon"
							aria-label={`Remove reminder: ${action}`}
							class="flex-none"
							onclick={() => {
								picked = reminders.filter((r) => r !== reminder);
								section?.focus();
							}}
						>
							<TrashIcon class="size-5" aria-hidden="true" />
						</Button>
					</div>
				{/each}
				{#if kindsNextTo(reminders).length > 0}
					<button
						type="button"
						class="flex min-h-touch cursor-pointer items-center gap-3 px-4 py-2.5 text-left font-medium -outline-offset-2 hover:bg-raised"
						onclick={() => void remind(null)}
					>
						<PlusIcon size={20} weight="bold" aria-hidden="true" class="flex-none" />
						{reminders.length === 0 ? 'Add reminder' : 'Add another reminder'}
					</button>
				{/if}
			</div>
		</section>
	{/if}

	{#if saving.failure !== null}
		<FormError message={saving.failure} />
	{/if}
	<Button type="submit" size="lg" loading={saving.busy}>
		{#if place === null}
			Add to stock
		{:else if spare === null}
			Add to {place.bike.name}
		{:else}
			Mount on {place.bike.name}
		{/if}
	</Button>
</form>
