<!--
  The usual parts for a bike that came with an import: its type, then the
  parts and since when they count, then the reminders. As in the guide for a
  new bike, everything is added at the end or nothing.
-->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { CheckIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import PageHeader from '#lib/components/app/page-header.svelte';
	import BuildCards from '#lib/components/setup/build-cards.svelte';
	import PartPicker from '#lib/components/setup/part-picker.svelte';
	import RulePicker from '#lib/components/setup/rule-picker.svelte';
	import Steps from '#lib/components/setup/steps.svelte';
	import RadioRow from '#lib/components/sheet/radio-row.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatDistance } from '#lib/format.js';
	import {
		buildRequest,
		isAdded,
		keepRules,
		lastServiceProblem,
		setupParts,
		setupRules,
		startProblem,
		type SetupPart,
		type SetupRule
	} from '#lib/setup.js';
	import { showToast } from '#lib/toast.svelte.js';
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
	let picked = $state<string | null>(null);
	const build = $derived(
		data.builds.find((b) => (picked === null ? b.bike_type === bike.bike_type : b.id === picked)) ??
			data.builds[0]
	);
	const ridden = $derived(bike.usage.distance);
	let since = $state<string | null>('first_ride');

	// Built when leaving a step, so going back keeps what was unticked.
	let parts = $state<SetupPart[]>([]);
	let partsFor = $state<string | null>(null);
	let rules = $state<SetupRule[]>([]);
	const addedCount = $derived(parts.filter((p) => isAdded(p, parts)).length);

	let saving = $state(false);
	let error = $state<string | null>(null);

	function go(to: (typeof steps)[number]): void {
		error = null;
		step = to;
		window.scrollTo({ top: 0 });
	}

	function next(event: SubmitEvent): void {
		event.preventDefault();
		error = null;
		if (build === undefined) {
			return;
		}
		if (step === 'type') {
			if (partsFor !== build.id) {
				parts = setupParts(build);
				partsFor = build.id;
			}
			go('parts');
		} else if (step === 'parts') {
			if (parts.some((p) => isAdded(p, parts) && startProblem(p, units, new Date()) !== null)) {
				error = 'Check the marked part.';
				return;
			}
			rules = keepRules(setupRules(parts, data.templates, data.types, units), rules);
			go('reminders');
		} else if (rules.some((rule) => lastServiceProblem(rule, new Date()) !== null)) {
			error = 'Check the marked reminder.';
		} else {
			void add(build.id);
		}
	}

	async function add(buildId: string): Promise<void> {
		saving = true;
		error = null;
		try {
			const result = await api.POST('/v1/bikes/{id}/build', {
				params: { path: { id: bike.id } },
				body: {
					...buildRequest(buildId, parts, rules, units),
					since: since === 'now' ? 'now' : 'first_ride'
				}
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				error = problem.detail ?? problem.title;
				return;
			}
			showToast(`${String(addedCount)} parts added`);
			await goto(bikePage, { replace: true });
		} catch {
			error = offline.detail ?? offline.title;
		} finally {
			saving = false;
		}
	}
</script>

<svelte:head>
	<title>{titles[step]}</title>
</svelte:head>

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
					chosen={build?.id ?? ''}
					onchoose={(id: string) => (picked = id)}
				/>
			</fieldset>
		{:else if step === 'parts'}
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
			<p class="px-4 text-small text-muted-foreground">
				Untick what your bike doesn’t have; parts on an unticked wheel go with it. Set the day for
				parts that are older or newer than the others. You can name the exact models later.
			</p>
			<PartPicker
				bind:parts
				usual={ridden > 0 && since !== 'now' ? 'First ride' : 'Today'}
				{units}
			/>
		{:else}
			<p class="px-4 text-muted-foreground">
				Tick what you want to be reminded of; the rest you can set up later. Intervals count from
				the last service. Without one, everything a part has ridden counts, so some may be due right
				away. We email you then.
			</p>
			<RulePicker bind:rules bike={bike.name} />
		{/if}
		{#if error !== null}
			<FormError message={error} />
		{/if}

		<div
			class="sticky bottom-[calc(var(--token-size-nav-bar)+env(safe-area-inset-bottom))] -mx-4 bg-background px-4 py-3 lg:bottom-0"
		>
			<Button type="submit" size="lg" class="w-full lg:w-auto lg:min-w-64" loading={saving}>
				{#if step === 'reminders'}
					<CheckIcon aria-hidden="true" />{`Add ${String(addedCount)} parts`}
				{:else}
					Continue
				{/if}
			</Button>
		</div>
	</form>
</main>
