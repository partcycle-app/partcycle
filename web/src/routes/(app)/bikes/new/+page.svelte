<!--
  Adds a bike: its name and what it has ridden, with the usual parts and
  reminders from the guide.
-->
<script lang="ts">
	import SetupGuide from '#lib/components/bikes/setup/setup-guide.svelte';
	import { untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { PlusCircleIcon } from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import { ComingSoonRow } from '#lib/components/coming-soon/index.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { distanceUnit, parseDistance } from '#lib/shared/format.js';
	import { cn } from '#lib/utils.js';
	import { showToast } from '#lib/shared/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const units = $derived(data.user.unit_system);
	const unit = $derived(distanceUnit(units));

	let name = $state('');
	// The first build (gravel) until the rider picks another.
	const setup = untrack(() => new BikeSetup(data, data.user.unit_system, data.builds[0]?.id));
	let ridden = $state('');
	let nameError = $state<string | null>(null);
	let riddenError = $state<string | null>(null);

	const usual = {
		label: 'Today',
		note: 'Everything the bike has ridden counts.',
		rides: 'everything the bike has ridden'
	};

	/** Says what is wrong with name and distance. */
	function aboutIsRight(): boolean {
		nameError = name.trim() === '' ? 'Give the bike a name.' : null;
		riddenError =
			parseDistance(ridden, units) === null
				? `Enter a distance in ${unit}, or leave it empty.`
				: null;
		return nameError === null && riddenError === null;
	}

	async function create(): Promise<string | null> {
		// One request: the server adds the parts and rules with the bike, or nothing.
		const answer = await ask(
			api.POST('/v1/bikes', {
				body: {
					name: name.trim(),
					is_default: data.firstBike,
					initial_distance: parseDistance(ridden, units) ?? 0,
					build: setup.request()
				}
			})
		);
		if (!answer.ok) {
			return answer.message;
		}
		showToast(`${answer.data.name} added`);
		await goto(resolve('/(app)/bikes/[id]', { id: answer.data.id }), { replace: true });
		return null;
	}

	const field =
		'min-w-0 flex-1 bg-transparent text-right font-semibold outline-none placeholder:font-normal placeholder:text-muted-foreground';
</script>

{#snippet about()}
	<div>
		<div class="segments">
			<label
				class="flex items-center gap-4 px-4 -outline-offset-2 outline-ring focus-within:outline-2"
			>
				<span class="font-medium">Name</span>
				<input
					autocomplete="off"
					placeholder="Grinder"
					bind:value={name}
					aria-invalid={nameError === null ? undefined : true}
					aria-describedby={nameError === null ? undefined : 'bike-name-error'}
					class={field}
				/>
			</label>
			<label
				class="flex items-center gap-4 px-4 py-2 -outline-offset-2 outline-ring focus-within:outline-2"
			>
				<span>
					<span class="block font-medium">Already ridden</span>
					<span class="block text-small text-muted-foreground">
						For parts without their own day
					</span>
				</span>
				<input
					inputmode="numeric"
					autocomplete="off"
					placeholder="0"
					bind:value={ridden}
					aria-invalid={riddenError === null ? undefined : true}
					aria-describedby="ridden-hint"
					class={cn(field, 'min-w-20')}
				/>
				<span class="-ml-2 text-muted-foreground">{unit}</span>
			</label>
		</div>
		<div class="flex flex-col gap-1 px-4 pt-2">
			{#if nameError !== null}
				<FormError id="bike-name-error" message={nameError} />
			{/if}
			{#if riddenError !== null}
				<FormError id="ridden-hint" message={riddenError} />
			{:else}
				<p id="ridden-hint" class="text-small text-muted-foreground">
					Without the rides you import. Leave it empty for a new bike.
				</p>
			{/if}
		</div>
	</div>
{/snippet}

{#snippet withoutParts()}
	<div class="segments">
		<ComingSoonRow
			icon={PlusCircleIcon}
			title="Start without parts"
			note="Build it up piece by piece"
		/>
	</div>
{/snippet}

<SetupGuide
	{setup}
	builds={data.builds}
	title="Add bike"
	back={{ href: resolve('/(app)'), label: 'Garage' }}
	bike={name.trim()}
	{usual}
	{units}
	submit="Add bike"
	submitParts={(count: number) => `Add bike with ${String(count)} parts`}
	check={aboutIsRight}
	save={create}
	{about}
	belowKinds={withoutParts}
/>
