<!-- Where the rides of each bike at Intervals.icu go, and how far back to read. -->
<script lang="ts">
	import { untrack } from 'svelte';
	import { CalendarBlankIcon, CheckIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import BikeMatch from '#lib/components/ride/bike-match.svelte';
	import RadioRow from '#lib/components/sheet/radio-row.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { formatDistance, type UnitSystem } from '#lib/format.js';
	import type { BikeType } from '#lib/bike-type.js';
	import { mapping, type Choice } from '#lib/import.js';
	import { gearChoices, gearMappings } from '#lib/intervals.js';
	import { toLocalInput } from '#lib/service.js';

	type Schemas = components['schemas'];

	let {
		connection,
		bikes,
		units,
		onsaved,
		oncancel
	}: {
		connection: Schemas['Connection'];
		/** Also retired ones: old rides may belong to them. */
		bikes: Schemas['Bike'][];
		units: UnitSystem;
		onsaved: () => Promise<void>;
		/** Without it there is nothing to go back to (first setup). */
		oncancel?: () => void;
	} = $props();

	const today = toLocalInput(new Date()).slice(0, 10);
	const first = $derived(connection.status === 'setup');

	// What the form starts with; from then on it is the user's.
	const start = untrack(() => ({
		choices: gearChoices(connection),
		withoutGear: first
			? bikes.find((bike) => bike.is_default)?.id
			: connection.without_gear_bike_id,
		from: connection.history_from ?? null
	}));
	const choices = $state(start.choices);
	const types = $state<Record<string, BikeType | undefined>>({});
	let withoutGear = $state<Choice | undefined>(
		start.withoutGear === null || start.withoutGear === undefined
			? 'unassigned'
			: `bike:${start.withoutGear}`
	);
	let history = $state<string | null>(start.from === null ? 'all' : 'from');
	let from = $state(start.from ?? today);

	let saving = $state(false);
	let error = $state<string | null>(null);

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		if (saving) {
			return;
		}
		saving = true;
		error = null;
		try {
			const result = await api.POST('/v1/integrations/{provider}/setup', {
				params: { path: { provider: 'intervals' } },
				body: {
					bikes: gearMappings(connection.gear, choices, types),
					without_gear: mapping('', withoutGear ?? 'unassigned').bike_id ?? null,
					history_from: history === 'from' ? from : null
				}
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				error = problem.detail ?? problem.title;
				return;
			}
			await onsaved();
		} catch {
			error = offline.detail ?? offline.title;
		} finally {
			saving = false;
		}
	}

	function note(gear: Schemas['ProviderBike']): string {
		return [
			gear.retired ? 'Retired' : '',
			gear.distance === null || gear.distance === undefined
				? ''
				: formatDistance(gear.distance, units),
			gear.unassigned_rides > 0
				? `${gear.unassigned_rides.toLocaleString('en-US')} ${gear.unassigned_rides === 1 ? 'ride' : 'rides'} without a bike`
				: ''
		]
			.filter(Boolean)
			.join(', ');
	}
</script>

<form onsubmit={save} class="flex flex-col gap-4.5">
	<section aria-labelledby="match-bikes">
		<h2 id="match-bikes" class="px-4 text-lead font-semibold">Match your bikes</h2>
		<p class="px-4 pb-3 text-small text-muted-foreground">
			Choose where the rides of each bike at Intervals.icu go. New bikes come without parts; you can
			change their name and type later.
		</p>
		<div class="segments">
			{#each connection.gear as gear (gear.key)}
				<BikeMatch
					id={`gear-${gear.key}`}
					name={gear.name ?? 'Bike without a name'}
					note={note(gear)}
					{bikes}
					create
					bind:value={choices[gear.key]}
					bind:type={types[gear.key]}
				/>
			{/each}
			<BikeMatch
				id="gear-none"
				name="Rides without a bike"
				note="No bike set at Intervals.icu"
				{bikes}
				bind:value={withoutGear}
			/>
		</div>
	</section>

	<fieldset>
		<legend class="px-4 pb-2 text-small font-medium text-muted-foreground">Bring in</legend>
		<div class="segments">
			<RadioRow
				name="history"
				value="all"
				bind:group={history}
				title="All rides"
				note="Rides that are already here are skipped"
			/>
			<RadioRow name="history" value="from" bind:group={history} title="Only rides from a day on" />
			{#if history === 'from'}
				<div class="flex items-center gap-3.5 py-1 pr-1.5 pl-4">
					<CalendarBlankIcon size={24} aria-hidden="true" class="flex-none" />
					<label for="history-from" class="flex-1 font-medium">First day</label>
					<Input
						id="history-from"
						type="date"
						required
						min="1970-01-01"
						max={today}
						bind:value={from}
						class="h-touch w-auto px-3"
					/>
				</div>
			{/if}
		</div>
	</fieldset>

	{#if error !== null}
		<FormError message={error} />
	{/if}
	<div class="flex gap-2">
		<Button
			type="submit"
			size="lg"
			loading={saving}
			class="flex-1 sm:flex-none desktop:h-dense desktop:text-small"
		>
			<CheckIcon aria-hidden="true" />
			{first ? 'Bring in rides' : 'Save'}
		</Button>
		{#if oncancel !== undefined}
			<Button
				size="lg"
				variant="tonal"
				disabled={saving}
				onclick={oncancel}
				class="desktop:h-dense desktop:text-small"
			>
				Cancel
			</Button>
		{/if}
	</div>
</form>
