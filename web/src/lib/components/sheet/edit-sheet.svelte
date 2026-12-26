<!--
	Corrects a part: its name and model, the day it was mounted where it hangs
	now, what it had ridden before, and when it was last
	serviced, which its reminders count from. If it replaced another part, that one
	comes off on the new day too, and the parts that came with it move along.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { CheckIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { dayProblem, startOfDay, toDayInput } from '#lib/day.js';
	import { formatShortDate, type UnitSystem } from '#lib/format.js';
	import { ruleAction } from '#lib/garage.js';
	import { findItem, itemName } from '#lib/mounting.js';
	import type { PartEdit } from '#lib/part-action.js';
	import { mountedSince } from '#lib/part.js';
	import type { Done } from '#lib/service.js';
	import { parseDistance } from '#lib/setup.js';

	let {
		subject,
		edit,
		rules,
		bikeName,
		units,
		ondone
	}: {
		subject: {
			id: string;
			name: string;
			type: components['schemas']['ComponentType'];
			mount: components['schemas']['CurrentMount'] | null;
		};
		edit: PartEdit;
		/** The part's reminders. */
		rules: components['schemas']['ServiceRule'][];
		bikeName: string | null;
		units: UnitSystem;
		ondone: (done: Done) => void;
	} = $props();

	const uid = $props.id();
	const now = new Date();
	const unit = $derived(units === 'imperial' ? 'mi' : 'km');

	// What the form shows at first; only what differs from it is saved.
	const before = untrack(() => ({
		model: [edit.brand, edit.model].filter(Boolean).join(' '),
		day: subject.mount === null ? '' : toDayInput(mountedSince(subject.mount)),
		wasOnBike: (subject.mount?.on_bike_since ?? null) !== null,
		ridden:
			edit.initial.distance === 0
				? ''
				: String(Math.round(edit.initial.distance / (units === 'imperial' ? 1609.344 : 1000)))
	}));
	let name = $state(untrack(() => subject.name));
	let model = $state(before.model);
	let day = $state(before.day);
	let ridden = $state(before.ridden);
	/** The wheel it is on, if that was mounted after the day. */
	const later = $derived(
		edit.parent !== null && toDayInput(new Date(edit.parent.at)) > day ? edit.parent : null
	);
	/** What was picked for a part older than that one, `null` until then. */
	let picked = $state<boolean | null>(null);
	/** Whether it was on the bike before: usually why an earlier day is entered. */
	const onBikeBefore = $derived(
		later !== null && bikeName !== null && (picked ?? (before.wasOnBike || day !== before.day))
	);

	/** The new day in the part's mount; `null` if there is nothing to change. */
	function moved(): components['schemas']['UpdateMount'] | null {
		// With the wheel in stock it can only be about the day.
		const stays = bikeName === null && before.wasOnBike;
		if (day === before.day && (picked === null || picked === before.wasOnBike)) {
			return null;
		}
		const from = startOfDay(day).toISOString();
		const joined = stays ? subject.mount?.mounted_at : onBikeBefore ? later?.at : undefined;
		return {
			...(joined !== undefined && Date.parse(from) < Date.parse(joined)
				? { mounted_at: joined, on_bike_since: from }
				: { mounted_at: from, on_bike_since: null }),
			move_replaced: true,
			move_parts: true
		};
	}

	// When each reminder's service was last done. `replace` has none: the
	// mounting day says it.
	const lastDays = untrack(() =>
		rules
			.filter((rule) => rule.kind !== 'replace')
			.map((rule) => {
				const service = rule.status.last_service_id ?? null;
				return {
					kind: rule.kind,
					service,
					before: service === null ? '' : toDayInput(new Date(rule.status.counted_from))
				};
			})
	);
	const last = $state(lastDays.map((entry) => entry.before));

	type Field = 'name' | 'day' | 'ridden' | 'last';
	let wrong = $state<{ field: Field; message: string; index?: number } | null>(null);
	let saving = $state(false);
	let failure = $state<string | null>(null);

	function check(): typeof wrong {
		if (name.trim() === '') {
			return { field: 'name', message: 'Give the part a name.' };
		}
		const dayError = day === before.day ? null : dayProblem(day, now);
		if (dayError !== null) {
			return { field: 'day', message: dayError };
		}
		if (parseDistance(ridden, units) === null) {
			return { field: 'ridden', message: `Enter a distance in ${unit}, or leave it empty.` };
		}
		for (const [index, entry] of lastDays.entries()) {
			const value = last[index] ?? '';
			const lastError = value === entry.before ? null : dayProblem(value, now);
			if (lastError !== null) {
				return { field: 'last', message: lastError, index };
			}
		}
		return null;
	}

	/** Corrects the latest service of each reminder, or records the first one. */
	async function saveServices(): Promise<string | null> {
		for (const [index, entry] of lastDays.entries()) {
			const value = last[index] ?? '';
			if (value === entry.before) {
				continue;
			}
			const performed_at = startOfDay(value).toISOString();
			const result =
				entry.service === null
					? await api.POST('/v1/services', {
							body: { component_id: subject.id, kind: entry.kind, performed_at }
						})
					: await api.PATCH('/v1/services/{id}', {
							params: { path: { id: entry.service } },
							body: { performed_at }
						});
			if (result.data === undefined) {
				const problem = problemOf(result);
				return problem.detail ?? problem.title;
			}
			// So that trying again adds nothing twice.
			entry.service = result.data.id;
			entry.before = value;
		}
		return null;
	}

	function changes(): components['schemas']['UpdateComponent'] {
		const body: components['schemas']['UpdateComponent'] = { name: name.trim() };
		if (model.trim() !== before.model) {
			const item = findItem(edit.catalog, subject.type, model);
			body.brand = item === null || item.generic ? null : item.brand;
			body.model = item?.model ?? (model.trim() === '' ? null : model.trim());
			body.catalog_item_id = item?.id ?? null;
		}
		if (ridden !== before.ridden) {
			const distance = parseDistance(ridden, units) ?? 0;
			const { distance: was, movingTime } = edit.initial;
			body.initial_distance = distance;
			// The hours before go with the distance; there is no field for them.
			body.initial_moving_time = was === 0 ? 0 : Math.round((movingTime * distance) / was);
		}
		return body;
	}

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		failure = null;
		wrong = check();
		if (wrong !== null) {
			return;
		}
		saving = true;
		try {
			// First, as only this can be refused for what else hung there.
			const body = moved();
			if (subject.mount !== null && body !== null) {
				const result = await api.PATCH('/v1/mounts/{id}', {
					params: { path: { id: subject.mount.id } },
					body
				});
				if (result.data === undefined) {
					const problem = problemOf(result);
					failure =
						problem.code === 'invalid_interval'
							? 'The part it replaced was mounted after that day. Pick a later one.'
							: (problem.detail ?? problem.title);
					saving = false;
					return;
				}
			}
			failure = await saveServices();
			if (failure !== null) {
				saving = false;
				return;
			}
			const result = await api.PATCH('/v1/components/{id}', {
				params: { path: { id: subject.id } },
				body: changes()
			});
			if (result.data !== undefined) {
				// Stays locked while the form closes and the page behind it loads.
				ondone({ message: `${result.data.name} saved` });
				return;
			}
			const problem = problemOf(result);
			failure = problem.detail ?? problem.title;
		} catch {
			failure = offline.detail ?? offline.title;
		}
		saving = false;
	}

	const row = 'flex items-center gap-4 px-4 -outline-offset-2 outline-ring focus-within:outline-2';
	const input =
		'min-w-0 flex-1 self-stretch bg-transparent text-right font-semibold outline-none placeholder:font-normal placeholder:text-muted-foreground';
</script>

{#snippet problem(field: Field)}
	{#if wrong?.field === field}
		<div class="px-4"><FormError id={`${uid}-${field}`} message={wrong.message} /></div>
	{/if}
{/snippet}

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	<div class="flex flex-col gap-2">
		<div class="segments">
			<label class={[row, 'cursor-text']}>
				<span class="font-medium">Name</span>
				<input
					autocomplete="off"
					maxlength={200}
					bind:value={name}
					aria-invalid={wrong?.field === 'name' ? true : undefined}
					aria-describedby={`${uid}-name`}
					class={input}
				/>
			</label>
			<label class={[row, 'cursor-text']}>
				<span class="font-medium">Brand and model</span>
				<input
					autocomplete="off"
					maxlength={200}
					list={`${uid}-models`}
					placeholder="Optional"
					bind:value={model}
					class={input}
				/>
			</label>
		</div>
		{@render problem('name')}
		<datalist id={`${uid}-models`}>
			{#each edit.catalog as entry (entry.id)}
				<option value={itemName(entry)}></option>
			{/each}
		</datalist>
	</div>

	<div class="flex flex-col gap-2">
		<div class="segments">
			{#if subject.mount !== null}
				<label class={row}>
					<span class="font-medium">Mounted on</span>
					<input
						type="date"
						max={toDayInput(now)}
						bind:value={day}
						aria-invalid={wrong?.field === 'day' ? true : undefined}
						aria-describedby={`${uid}-day ${uid}-hint`}
						class="ml-auto self-stretch bg-transparent font-semibold outline-none"
					/>
				</label>
			{/if}
			<label class={[row, 'cursor-text']}>
				<span class="font-medium">Ridden before</span>
				<input
					inputmode="numeric"
					autocomplete="off"
					placeholder="0"
					bind:value={ridden}
					aria-invalid={wrong?.field === 'ridden' ? true : undefined}
					aria-describedby={`${uid}-ridden ${uid}-hint`}
					class={input}
				/>
				<span class="-ml-2 text-muted-foreground">{unit}</span>
			</label>
			{#if later !== null && bikeName !== null}
				<label class={[row, 'cursor-pointer']}>
					<span class="flex-1 font-medium">On {bikeName} before the {later.name}</span>
					<input
						type="checkbox"
						checked={onBikeBefore}
						onchange={(event) => (picked = event.currentTarget.checked)}
						aria-describedby={`${uid}-hint`}
						class="size-5.5 flex-none accent-foreground"
					/>
				</label>
			{/if}
		</div>
		{@render problem('day')}
		{@render problem('ridden')}
		<p id={`${uid}-hint`} class="px-4 text-small text-muted-foreground">
			{#if subject.mount === null}
				What it had ridden before its first ride here. It is added to the rides.
			{:else if later !== null && !onBikeBefore}
				Only rides since the {later.name} was mounted, {formatShortDate(new Date(later.at), now)},
				count, plus what it had ridden before.
			{:else}
				Rides{bikeName === null ? '' : ` on ${bikeName}`} from that day on count, plus what it had ridden
				before.
			{/if}
			{#if edit.carries}
				Parts that came with it get the same day.
			{/if}
		</p>
	</div>

	{#if lastDays.length > 0}
		<fieldset class="flex flex-col gap-2">
			<legend class="px-4 pb-2 text-small font-medium text-muted-foreground">Last service</legend>
			<div class="segments">
				{#each lastDays as entry, index (entry.kind)}
					<label class={row}>
						<span class="font-medium">{ruleAction(entry.kind)}</span>
						<input
							type="date"
							max={toDayInput(now)}
							bind:value={last[index]}
							aria-invalid={wrong?.index === index ? true : undefined}
							aria-describedby={`${uid}-last ${uid}-last-hint`}
							class="ml-auto self-stretch bg-transparent font-semibold outline-none"
						/>
					</label>
				{/each}
			</div>
			{@render problem('last')}
			<p id={`${uid}-last-hint`} class="px-4 text-small text-muted-foreground">
				Reminders count from here. Without a day, everything the part has ridden counts.
			</p>
		</fieldset>
	{/if}

	{#if failure !== null}
		<FormError message={failure} />
	{/if}
	<Button type="submit" size="lg" loading={saving}>
		<CheckIcon aria-hidden="true" />Save
	</Button>
</form>
