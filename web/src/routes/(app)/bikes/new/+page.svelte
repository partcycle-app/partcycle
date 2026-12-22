<!--
  Setup guide for a new bike: name and type, the generic parts of that type,
  and the suggested service rules for them. Everything is created at the end,
  so leaving halfway leaves nothing behind.
-->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ArrowRightIcon, CaretLeftIcon, CheckIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import FullSuspension from '#lib/components/bike/drawings/full-suspension.svelte';
	import Gravel from '#lib/components/bike/drawings/gravel.svelte';
	import Hardtail from '#lib/components/bike/drawings/hardtail.svelte';
	import Road from '#lib/components/bike/drawings/road.svelte';
	import { view } from '#lib/components/bike/layout.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Label } from '#lib/components/ui/label/index.js';
	import {
		buildRequest,
		groupParts,
		isAdded,
		parseDistance,
		setupParts,
		setupRules,
		type SetupPart,
		type SetupRule
	} from '#lib/setup.js';
	import { showToast } from '#lib/toast.svelte.js';
	import { cn } from '#lib/utils.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const units = $derived(data.user.unit_system);
	const unit = $derived(units === 'imperial' ? 'mi' : 'km');

	const steps = ['bike', 'parts', 'reminders'] as const;
	let step = $state<(typeof steps)[number]>('bike');
	const stepIndex = $derived(steps.indexOf(step));

	let name = $state('');
	// The first build (gravel) until the rider picks another.
	let picked = $state<string | null>(null);
	const buildId = $derived(picked ?? data.builds[0]?.id ?? '');
	const build = $derived(data.builds.find((b) => b.id === buildId));
	let ridden = $state('');
	let nameError = $state<string | null>(null);
	let riddenError = $state<string | null>(null);

	// Built when leaving a step, so going back keeps what was unticked.
	let parts = $state<SetupPart[]>([]);
	let partsFor = $state<string | null>(null);
	let rules = $state<SetupRule[]>([]);

	const groups = $derived(groupParts(parts));
	const typeName = $derived(build?.name ?? '');
	const addedCount = $derived(parts.filter((p) => isAdded(p, parts)).length);

	let saving = $state(false);
	let error = $state<string | null>(null);

	function next(event: SubmitEvent): void {
		event.preventDefault();
		error = null;
		if (step === 'bike') {
			nameError = name.trim() === '' ? 'Give the bike a name.' : null;
			riddenError =
				parseDistance(ridden, units) === null
					? `Enter a distance in ${unit}, or leave it empty.`
					: null;
			if (nameError !== null || riddenError !== null) {
				return;
			}
			if (build === undefined) {
				return;
			}
			if (partsFor !== build.id) {
				parts = setupParts(build);
				partsFor = build.id;
			}
			step = 'parts';
		} else if (step === 'parts') {
			const fresh = setupRules(parts, data.templates, data.types, units);
			const before = new Map(rules.map((r) => [r.key, r.selected]));
			rules = fresh.map((r) => ({ ...r, selected: before.get(r.key) ?? true }));
			step = 'reminders';
		} else {
			void create();
		}
		window.scrollTo({ top: 0 });
	}

	function back(): void {
		step = steps[Math.max(stepIndex - 1, 0)] ?? 'bike';
		window.scrollTo({ top: 0 });
	}

	function message(result: { error?: unknown; response: Response }): string {
		const problem = problemOf(result);
		return problem.detail ?? problem.title;
	}

	async function create(): Promise<void> {
		saving = true;
		error = null;
		try {
			// One request: the server adds the parts and rules with the bike, or nothing.
			const result = await api.POST('/v1/bikes', {
				body: {
					name: name.trim(),
					is_default: data.firstBike,
					initial_distance: parseDistance(ridden, units) ?? 0,
					build: buildRequest(buildId, parts, rules)
				}
			});
			if (result.data === undefined) {
				error = message(result);
				return;
			}
			showToast(`${result.data.name} added`);
			await goto(resolve('/(app)/bikes/[id]', { id: result.data.id }), { replace: true });
		} catch {
			error = offline.detail ?? offline.title;
		} finally {
			saving = false;
		}
	}

	const titles = {
		bike: 'Add a bike',
		parts: 'Check the parts',
		reminders: 'Reminders'
	} as const;
	const sectionTitle =
		'font-mono text-label font-medium tracking-[0.08em] text-muted-foreground uppercase';
</script>

<svelte:head>
	<title>{titles[step]}</title>
</svelte:head>

<main class="mx-auto flex max-w-3xl flex-col gap-4 px-5 pt-6 pb-6">
	{#if step === 'bike'}
		<a
			href={resolve('/(app)')}
			class="-ml-2 flex min-h-11 w-fit items-center gap-1 rounded-lg px-2 text-link hover:bg-accent"
		>
			<CaretLeftIcon size={18} weight="bold" aria-hidden="true" /> Garage
		</a>
	{:else}
		<button
			type="button"
			onclick={back}
			class="-ml-2 flex min-h-11 w-fit items-center gap-1 rounded-lg px-2 text-link hover:bg-accent"
		>
			<CaretLeftIcon size={18} weight="bold" aria-hidden="true" /> Back
		</button>
	{/if}

	<div class="flex gap-1.5" aria-hidden="true">
		{#each steps as s, i (s)}
			<span class={cn('h-1 flex-1 rounded-full bg-border', i <= stepIndex && 'bg-brand')}></span>
		{/each}
	</div>
	<p class={sectionTitle}>
		Step {stepIndex + 1} of {steps.length}{step === 'bike' ? '' : ` · ${typeName}`}
	</p>
	<h1 class="-mt-2 text-heading leading-tight font-heading tracking-tight">{titles[step]}</h1>

	<form class="flex flex-col gap-4" onsubmit={next} novalidate>
		{#if step === 'bike'}
			<div class="flex flex-col gap-2">
				<Label for="bike-name">Name</Label>
				<Input
					id="bike-name"
					autocomplete="off"
					placeholder="e.g. Grinder"
					bind:value={name}
					aria-invalid={nameError === null ? undefined : true}
					aria-describedby={nameError === null ? undefined : 'bike-name-error'}
				/>
				{#if nameError !== null}
					<p id="bike-name-error" class="text-small text-destructive">{nameError}</p>
				{/if}
			</div>

			<fieldset class="flex flex-col gap-2">
				<legend class="mb-2 font-semibold">What kind of bike is it?</legend>
				<p class="-mt-1 mb-1 text-small text-muted-foreground">
					We add the usual parts with reminders. You can untick what your bike doesn’t have.
				</p>
				<div class="grid grid-cols-2 gap-2.5">
					{#each data.builds as option (option.id)}
						<label
							class={cn(
								'flex cursor-pointer flex-col gap-2 rounded-lg border bg-card p-3 hover:bg-accent has-[:focus-visible]:ring-3 has-[:focus-visible]:ring-ring/50',
								buildId === option.id && 'border-2 border-brand p-[11px]'
							)}
						>
							<input
								type="radio"
								name="build"
								value={option.id}
								checked={buildId === option.id}
								onchange={() => (picked = option.id)}
								class="sr-only"
							/>
							<svg
								viewBox={`${String(view.x)} ${String(view.y)} ${String(view.width)} ${String(view.height)}`}
								fill="none"
								stroke-linecap="round"
								stroke-linejoin="round"
								class="h-auto w-full rounded-md border bg-background"
								aria-hidden="true"
							>
								{#if option.bike_type === 'road'}
									<Road />
								{:else if option.bike_type === 'hardtail'}
									<Hardtail />
								{:else if option.bike_type === 'full_suspension'}
									<FullSuspension />
								{:else}
									<Gravel />
								{/if}
							</svg>
							<span class="font-semibold">{option.name}</span>
							<span class="-mt-2 text-small text-muted-foreground">
								{option.parts.filter((p) => !p.optional).length} parts
							</span>
						</label>
					{/each}
				</div>
			</fieldset>

			<div class="flex flex-col gap-2">
				<Label for="ridden">Already ridden</Label>
				<div class="relative">
					<Input
						id="ridden"
						inputmode="numeric"
						autocomplete="off"
						placeholder="0"
						bind:value={ridden}
						class="pr-12 font-mono tabular-nums"
						aria-invalid={riddenError === null ? undefined : true}
						aria-describedby="ridden-hint"
					/>
					<span
						class="pointer-events-none absolute inset-y-0 right-3 flex items-center text-muted-foreground"
					>
						{unit}
					</span>
				</div>
				<p
					id="ridden-hint"
					class={cn('text-small text-muted-foreground', riddenError !== null && 'text-destructive')}
				>
					{riddenError ?? 'Before the rides you import. Leave empty for a new bike.'}
				</p>
			</div>
		{:else if step === 'parts'}
			<p class="-mt-2 text-muted-foreground">
				Generic parts of the {typeName} build, mounted from today. Untick what your bike doesn’t have;
				parts on an unticked wheel go with it. Pick the exact models later.
			</p>
			{#each groups as group (group.key)}
				<section class="flex flex-col gap-2" aria-labelledby={`group-${group.key}`}>
					<h2 id={`group-${group.key}`} class={sectionTitle}>{group.label}</h2>
					<ul class="rounded-lg border bg-card">
						{#each group.parts as part (part.path)}
							{@const added = isAdded(part, parts)}
							{@const blocked = part.selected && !added}
							<li class="border-b last:border-b-0">
								<label
									class={cn(
										'flex min-h-12 cursor-pointer items-center gap-3 px-3 py-2 hover:bg-accent',
										blocked && 'cursor-default text-muted-foreground hover:bg-transparent'
									)}
								>
									<input
										type="checkbox"
										bind:checked={part.selected}
										disabled={blocked}
										class="size-5 flex-none accent-primary"
									/>
									<span class="flex-1 font-semibold">{part.name}</span>
									{#if part.subtype !== null}
										<span class="text-small text-muted-foreground">
											{part.subtype === 'rigid' ? 'Rigid' : 'Air'}
										</span>
									{/if}
								</label>
							</li>
						{/each}
					</ul>
				</section>
			{/each}
		{:else}
			<p class="-mt-2 text-muted-foreground">
				Intervals from the makers’ service guides. We remind you by email when one is due.
			</p>
			{#if rules.length === 0}
				<p class="rounded-lg border border-dashed p-4 text-center text-muted-foreground">
					No reminders for these parts.
				</p>
			{:else}
				<ul class="rounded-lg border bg-card">
					{#each rules as rule (rule.key)}
						<li class="border-b last:border-b-0">
							<label
								class="flex min-h-12 cursor-pointer items-center gap-3 px-3 py-2 hover:bg-accent"
							>
								<input
									type="checkbox"
									bind:checked={rule.selected}
									class="size-5 flex-none accent-primary"
								/>
								<span class="flex min-w-0 flex-1 flex-col">
									<span class="font-semibold">{rule.title}</span>
									<span class="text-small text-muted-foreground">
										{rule.subject ?? name.trim()}
									</span>
								</span>
							</label>
						</li>
					{/each}
				</ul>
			{/if}
			{#if error !== null}
				<p role="alert" class="text-small text-destructive">{error}</p>
			{/if}
		{/if}

		<Button type="submit" size="lg" class="mt-2 w-full" disabled={saving}>
			{#if step === 'reminders'}
				<CheckIcon aria-hidden="true" />
				{saving ? 'Adding…' : `Add bike with ${String(addedCount)} parts`}
			{:else}
				Continue <ArrowRightIcon aria-hidden="true" />
			{/if}
		</Button>
	</form>
</main>
