<!--
  The usual parts for a bike that came with an import: its type, then the
  parts and since when they count, then the reminders. As in the guide for a
  new bike, everything is added at the end or nothing, and wide screens have it
  on one page.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { CheckIcon } from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import BuildCards from '#lib/components/bikes/setup/build-cards.svelte';
	import PartPicker from '#lib/components/bikes/setup/part-picker.svelte';
	import RulePicker from '#lib/components/bikes/setup/rule-picker.svelte';
	import SetupReminder from '#lib/components/bikes/setup/setup-reminder.svelte';
	import Steps from '#lib/components/bikes/setup/steps.svelte';
	import WideSetup from '#lib/components/bikes/setup/wide-setup.svelte';
	import RadioRow from '#lib/components/ui/radio-row.svelte';
	import type { ReminderHeader } from '#lib/service/reminder.js';
	import { SetupReminding } from '#lib/bikes/setup-reminding.svelte.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatDistance } from '#lib/shared/format.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import { showToast } from '#lib/shared/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const units = $derived(data.user.unit_system);
	const bike = $derived(data.bike);
	const bikePage = $derived(resolve('/(app)/bikes/[id]', { id: bike.id }));

	const steps = ['type', 'parts', 'reminders'] as const;
	const titles = {
		type: 'What kind of bike?',
		parts: 'Check the parts',
		reminders: 'Reminders'
	} as const;
	let step = $state<(typeof steps)[number]>('type');
	const stepIndex = $derived(steps.indexOf(step));

	// The bike's type if it has one, else the first build.
	const setup = untrack(
		() =>
			new BikeSetup(
				data,
				data.user.unit_system,
				(data.builds.find((b) => b.bike_type === data.bike.bike_type) ?? data.builds[0])?.id
			)
	);
	const reminding = new SetupReminding();
	const wide = new MediaQuery('min-width: 80rem');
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

	const saving = new Saving();

	function go(to: (typeof steps)[number]): void {
		saving.failure = null;
		step = to;
		window.scrollTo({ top: 0 });
	}

	function next(event: SubmitEvent): void {
		event.preventDefault();
		saving.failure = null;
		if (setup.build === undefined) {
			return;
		}
		if (step === 'type') {
			go('parts');
		} else if (step === 'parts') {
			saving.failure = setup.partsProblem(new Date());
			if (saving.failure === null) {
				go('reminders');
			}
		} else {
			submit();
		}
	}

	function submit(): void {
		const now = new Date();
		saving.failure = setup.partsProblem(now) ?? setup.rulesProblem(now);
		if (saving.failure === null) {
			void add();
		}
	}

	async function add(): Promise<void> {
		await saving.run(async () => {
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
		});
	}
</script>

<svelte:head>
	<title>{wide.current ? 'Add the usual parts' : titles[step]}</title>
</svelte:head>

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

{#if wide.current}
	<WideSetup
		{setup}
		builds={data.builds}
		title="Add the usual parts"
		back={{ href: bikePage, label: bike.name }}
		bike={bike.name}
		{usual}
		{units}
		submit="Add parts"
		saving={saving.busy}
		error={saving.failure}
		onsubmit={submit}
		fields={start}
	/>
{:else if reminding.target !== null}
	<main class="mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7 pb-6 lg:pt-5">
		<SetupReminder
			{setup}
			target={reminding.target}
			onclose={() => {
				reminding.close();
			}}
		>
			{#snippet header({ title: heading, note, back: close }: ReminderHeader)}
				<PageHeader title={heading} {note} back={{ label: 'Reminders', onclick: close }} />
			{/snippet}
		</SetupReminder>
	</main>
{:else}
	<main class="mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7 pb-6 lg:pt-5">
		<PageHeader
			title={titles[step]}
			note={bike.name}
			back={step === 'type'
				? { href: bikePage, label: bike.name }
				: {
						onclick: () => {
							go(steps[Math.max(stepIndex - 1, 0)] ?? 'type');
						},
						label: 'the step before'
					}}
		/>
		<Steps current={stepIndex} count={steps.length} />

		<form class="flex flex-col gap-4.5 pt-1.5" onsubmit={next} novalidate>
			{#if step === 'type'}
				<fieldset>
					<legend class="px-1 pb-3 text-muted-foreground">
						We add the usual parts. Untick in the next step what your bike doesn’t have.
					</legend>
					<BuildCards
						builds={data.builds}
						chosen={setup.buildId}
						onchoose={(id: string) => {
							setup.choose(id);
						}}
					/>
				</fieldset>
			{:else if step === 'parts'}
				{@render start()}
				<p class="px-4 text-small text-muted-foreground">
					Untick what your bike doesn’t have; parts on an unticked wheel go with it. Set the day for
					parts that are older or newer than the others. You can name the exact models later.
				</p>
				<PartPicker bind:parts={setup.parts} {usual} {units} />
			{:else}
				<p class="px-4 text-muted-foreground">
					Tick what you want to be reminded of, or add your own with +; the rest you can set up
					later. Intervals count from the last service. Without one, everything a part has ridden
					counts, so some may be due right away. We email you then.
				</p>
				<RulePicker {setup} {reminding} bike={bike.name} />
			{/if}
			{#if saving.failure !== null}
				<FormError message={saving.failure} />
			{/if}

			<div
				class="sticky bottom-[calc(var(--token-size-nav-bar)+env(safe-area-inset-bottom))] -mx-4 bg-background px-4 py-3 lg:bottom-0"
			>
				<Button type="submit" size="lg" class="w-full lg:w-auto lg:min-w-64" loading={saving.busy}>
					{#if step === 'reminders'}
						<CheckIcon aria-hidden="true" />{`Add ${String(setup.added.length)} parts`}
					{:else}
						Continue
					{/if}
				</Button>
			</div>
		</form>
	</main>
{/if}
