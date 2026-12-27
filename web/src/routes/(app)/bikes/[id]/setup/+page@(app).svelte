<!--
  The usual parts for a bike that came with an import, from the guide, and
  since when they count.
-->
<script lang="ts">
	import SetupGuide from '#lib/components/bikes/setup/setup-guide.svelte';
	import { untrack } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import RadioRow from '#lib/components/ui/radio-row.svelte';
	import { formatDistance } from '#lib/shared/format.js';
	import { showToast } from '#lib/shared/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const units = $derived(data.user.unit_system);
	const bike = $derived(data.bike);
	const bikePage = $derived(resolve('/(app)/bikes/[id]', { id: bike.id }));

	// The bike's type if it has one, else the first build.
	const setup = untrack(
		() =>
			new BikeSetup(
				data,
				data.user.unit_system,
				(data.builds.find((b) => b.bike_type === data.bike.bike_type) ?? data.builds[0])?.id
			)
	);
	const ridden = $derived(bike.usage.distance);
	let since = $state<string | null>('first_ride');
	const usual = $derived(
		ridden > 0 && since !== 'now'
			? {
					label: 'First ride',
					note: 'All rides of the bike count.',
					rides: 'all rides of the bike'
				}
			: {
					label: 'Today',
					note: 'Rides from today on count.',
					rides: 'all rides from today on'
				}
	);

	async function add(): Promise<string | null> {
		const answer = await ask(
			api.POST('/v1/bikes/{id}/build', {
				params: { path: { id: bike.id } },
				body: { ...setup.request(), since: since === 'now' ? 'now' : 'first_ride' }
			})
		);
		if (!answer.ok) {
			return answer.message;
		}
		showToast(`${String(setup.added.length)} parts added`);
		// Anew: the way back may have loaded it already, without the parts.
		await goto(bikePage, { replace: true, refreshAll: true });
		return null;
	}
</script>

{#snippet start()}
	{#if ridden > 0}
		<fieldset>
			<legend class="px-4 pb-2 text-small font-medium text-muted-foreground">
				Count the parts from
			</legend>
			<div class="segments">
				<RadioRow
					name="since"
					value="first_ride"
					bind:group={since}
					title="The first ride"
					note="They have done all the bike’s rides"
					figure={formatDistance(ridden, units)}
				/>
				<RadioRow
					name="since"
					value="now"
					bind:group={since}
					title="Today"
					note="They are new"
					figure={formatDistance(0, units)}
				/>
			</div>
		</fieldset>
	{/if}
{/snippet}

<SetupGuide
	{setup}
	builds={data.builds}
	title="Add the usual parts"
	back={{ href: bikePage, label: bike.name }}
	bike={bike.name}
	note={bike.name}
	{usual}
	{units}
	submit="Add parts"
	submitParts={(count: number) => `Add ${String(count)} parts`}
	save={add}
	about={start}
/>
