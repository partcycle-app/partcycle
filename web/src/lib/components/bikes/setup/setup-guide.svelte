<!--
  The guide that sets up a bike with its usual parts and reminders, for a new
  bike or one that has none yet: on a phone the kind of bike, its parts and the
  reminders in steps, on wide screens all on one page. Nothing is saved before
  the end, so leaving halfway leaves nothing behind.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { CheckIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import type { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import type { UsualStart } from '#lib/bikes/setup.js';
	import { SetupReminding } from '#lib/bikes/setup-reminding.svelte.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import type { ReminderHeader } from '#lib/service/reminder.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import BuildCards from './build-cards.svelte';
	import PartPicker from './part-picker.svelte';
	import RulePicker from './rule-picker.svelte';
	import SetupReminder from './setup-reminder.svelte';
	import Steps from './steps.svelte';
	import { wideSetup } from '#lib/components/bikes/lazy.js';

	let {
		setup,
		builds,
		title,
		back,
		bike,
		note,
		usual,
		units,
		submit,
		submitParts,
		check = () => true,
		save,
		about,
		belowKinds
	}: {
		setup: BikeSetup;
		builds: components['schemas']['CatalogBuild'][];
		/** Of the page on wide screens; the steps have their own. */
		title: string;
		/** Where the guide was opened. */
		back: { href: string };
		/** The bike's name, empty while it has none. */
		bike: string;
		/** Below the title of a step. */
		note?: string;
		usual: UsualStart;
		units: UnitSystem;
		/** Label of the button on wide screens. */
		submit: string;
		/** The same with the number of parts, for the last step. */
		submitParts: (count: number) => string;
		/** Whether what `about` asks for is right; it says itself what is not. */
		check?: () => boolean;
		/** Saves everything and leaves. Says what went wrong, `null` for nothing. */
		save: () => Promise<string | null>;
		/** What to fill in about the bike itself. */
		about: Snippet;
		/** Another way to start, next to the kinds of bikes. */
		belowKinds?: Snippet;
	} = $props();

	wideSetup.follow();
	const WideSetup = $derived(wideSetup.current);

	const titles = {
		type: 'What kind of bike?',
		parts: 'Check the parts',
		reminders: 'Reminders'
	} as const;
	const steps = ['type', 'parts', 'reminders'] as const;
	let step = $state<(typeof steps)[number]>('type');
	const stepIndex = $derived(steps.indexOf(step));

	const reminding = new SetupReminding();
	const saving = new Saving();

	function go(to: (typeof steps)[number]): void {
		saving.failure = null;
		step = to;
		window.scrollTo({ top: 0 });
	}

	function stepBack(): void {
		go(steps[Math.max(stepIndex - 1, 0)] ?? 'type');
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
			if (!check()) {
				window.scrollTo({ top: 0 });
				return;
			}
			saving.failure = setup.partsProblem(new Date());
			if (saving.failure === null) {
				go('reminders');
			}
		} else {
			finish();
		}
	}

	function finish(): void {
		const now = new Date();
		saving.failure = setup.partsProblem(now) ?? setup.rulesProblem(now);
		if (saving.failure === null) {
			void saving.run(save);
		}
	}
</script>

<svelte:head>
	<title>{WideSetup !== null ? title : titles[step]}</title>
</svelte:head>

{#snippet fields()}
	{@render about()}
	{@render belowKinds?.()}
{/snippet}

{#if WideSetup !== null}
	<WideSetup
		{setup}
		{builds}
		{title}
		{back}
		{bike}
		{usual}
		{units}
		{submit}
		saving={saving.busy}
		error={saving.failure}
		onsubmit={() => {
			saving.failure = null;
			if (check()) {
				finish();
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
			{#snippet header({ title: heading, note: below, back: close }: ReminderHeader)}
				<PageHeader title={heading} note={below} back={{ label: 'Reminders', onclick: close }} />
			{/snippet}
		</SetupReminder>
	</main>
{:else}
	<main class="mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7 pb-6 lg:pt-5">
		<PageHeader
			title={titles[step]}
			{note}
			back={step === 'type' ? back : { onclick: stepBack, label: 'the step before' }}
		/>
		<Steps current={stepIndex} count={steps.length} />

		<form class="flex flex-col gap-4.5 pt-1.5" onsubmit={next} novalidate>
			{#if step === 'type'}
				<fieldset>
					<legend class="px-1 pb-3 text-muted-foreground">
						We add the usual parts. Untick in the next step what your bike doesn’t have.
					</legend>
					<BuildCards
						{builds}
						chosen={setup.buildId}
						onchoose={(id: string) => {
							setup.choose(id);
						}}
					/>
				</fieldset>
				{@render belowKinds?.()}
			{:else if step === 'parts'}
				{@render about()}
				<p class="px-4 text-small text-muted-foreground">
					Tap a part to add its brand and model; you can do so later, too. Untick what your bike
					doesn’t have; parts on an unticked wheel go with it. Set the day for parts that are older
					or newer than the others.
				</p>
				<PartPicker {setup} {usual} {units} />
			{:else}
				<p class="px-4 text-muted-foreground">
					Tick what you want to be reminded of, or add your own with +; the rest you can set up
					later. Intervals count from the last service. Without one, everything a part has ridden
					counts, so some may be due right away. We email you then.
				</p>
				<RulePicker {setup} {reminding} {bike} />
			{/if}
			{#if saving.failure !== null}
				<FormError message={saving.failure} />
			{/if}

			<div
				class="sticky bottom-[calc(var(--token-size-nav-bar)+env(safe-area-inset-bottom))] -mx-4 bg-background px-4 py-3 lg:bottom-0"
			>
				<Button type="submit" size="lg" class="w-full lg:w-auto lg:min-w-64" loading={saving.busy}>
					{#if step === 'reminders'}
						<CheckIcon aria-hidden="true" />{submitParts(setup.added.length)}
					{:else}
						Continue
					{/if}
				</Button>
			</div>
		</form>
	</main>
{/if}
