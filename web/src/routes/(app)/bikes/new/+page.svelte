<!--
  Setup guide for a new bike: its type, then name and the generic parts of
  that type, then the suggested service rules for them; on wide screens all on
  one page. Everything is created at the end, so leaving halfway leaves nothing
  behind.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { CheckIcon, PlusCircleIcon } from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import { ComingSoonRow } from '#lib/components/coming-soon/index.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import BuildCards from '#lib/components/bikes/setup/build-cards.svelte';
	import PartPicker from '#lib/components/bikes/setup/part-picker.svelte';
	import RulePicker from '#lib/components/bikes/setup/rule-picker.svelte';
	import SetupReminder from '#lib/components/bikes/setup/setup-reminder.svelte';
	import Steps from '#lib/components/bikes/setup/steps.svelte';
	import WideSetup from '#lib/components/bikes/setup/wide-setup.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import { parseDistance } from '#lib/shared/format.js';
	import { cn } from '#lib/utils.js';
	import type { ReminderHeader } from '#lib/service/reminder.js';
	import { SetupReminding } from '#lib/bikes/setup-reminding.svelte.js';
	import { showToast } from '#lib/shared/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const units = $derived(data.user.unit_system);
	const unit = $derived(units === 'imperial' ? 'mi' : 'km');

	const steps = ['type', 'parts', 'reminders'] as const;
	let step = $state<(typeof steps)[number]>('type');
	const stepIndex = $derived(steps.indexOf(step));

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

	const reminding = new SetupReminding();
	const wide = new MediaQuery('min-width: 80rem');

	const saving = new Saving();

	/** Says what is wrong with name and distance. */
	function aboutIsRight(): boolean {
		nameError = name.trim() === '' ? 'Give the bike a name.' : null;
		riddenError =
			parseDistance(ridden, units) === null
				? `Enter a distance in ${unit}, or leave it empty.`
				: null;
		return nameError === null && riddenError === null;
	}

	function next(event: SubmitEvent): void {
		event.preventDefault();
		saving.failure = null;
		if (step === 'type') {
			if (setup.build !== undefined) {
				go('parts');
			}
		} else if (step === 'parts') {
			if (!aboutIsRight()) {
				window.scrollTo({ top: 0 });
				return;
			}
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
			void create();
		}
	}

	function go(to: (typeof steps)[number]): void {
		step = to;
		window.scrollTo({ top: 0 });
	}

	function back(): void {
		saving.failure = null;
		go(steps[Math.max(stepIndex - 1, 0)] ?? 'type');
	}

	async function create(): Promise<void> {
		await saving.run(async () => {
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
		});
	}

	const titles = {
		type: 'What kind of bike?',
		parts: 'Check the parts',
		reminders: 'Reminders'
	} as const;
	const title = $derived(titles[step]);
	const field =
		'min-w-0 flex-1 bg-transparent text-right font-semibold outline-none placeholder:font-normal placeholder:text-muted-foreground';
</script>

<svelte:head>
	<title>{wide.current ? 'Add bike' : title}</title>
</svelte:head>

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

{#snippet fields()}
	{@render about()}
	{@render withoutParts()}
{/snippet}

{#if wide.current}
	<WideSetup
		{setup}
		builds={data.builds}
		title="Add bike"
		back={{ href: resolve('/(app)'), label: 'Garage' }}
		bike={name.trim()}
		{usual}
		{units}
		submit="Add bike"
		saving={saving.busy}
		error={saving.failure}
		onsubmit={() => {
			saving.failure = null;
			if (aboutIsRight()) {
				submit();
			}
		}}
		{fields}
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
			{title}
			back={step === 'type'
				? { href: resolve('/(app)'), label: 'Garage' }
				: { onclick: back, label: 'the step before' }}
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
				{@render withoutParts()}
			{:else if step === 'parts'}
				{@render about()}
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
				<RulePicker {setup} {reminding} bike={name.trim()} />
			{/if}
			{#if saving.failure !== null}
				<FormError message={saving.failure} />
			{/if}

			<div
				class="sticky bottom-[calc(var(--token-size-nav-bar)+env(safe-area-inset-bottom))] -mx-4 bg-background px-4 py-3 lg:bottom-0"
			>
				<Button type="submit" size="lg" class="w-full lg:w-auto lg:min-w-64" loading={saving.busy}>
					{#if step === 'reminders'}
						<CheckIcon aria-hidden="true" />{`Add bike with ${String(setup.added.length)} parts`}
					{:else}
						Continue
					{/if}
				</Button>
			</div>
		</form>
	</main>
{/if}
