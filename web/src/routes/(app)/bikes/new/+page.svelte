<!--
  Setup guide for a new bike: its type, then name and the generic parts of
  that type, then the suggested service rules for them. Everything is created
  at the end, so leaving halfway leaves nothing behind.
-->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { CheckIcon, PlusCircleIcon } from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import BikeDrawing from '#lib/components/bike/bike-drawing.svelte';
	import PageHeader from '#lib/components/app/page-header.svelte';
	import { ComingSoonRow } from '#lib/components/coming-soon/index.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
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

	const steps = ['type', 'parts', 'reminders'] as const;
	let step = $state<(typeof steps)[number]>('type');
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
	const addedCount = $derived(parts.filter((p) => isAdded(p, parts)).length);

	let saving = $state(false);
	let error = $state<string | null>(null);

	function next(event: SubmitEvent): void {
		event.preventDefault();
		error = null;
		if (step === 'type') {
			if (build === undefined) {
				return;
			}
			if (partsFor !== build.id) {
				parts = setupParts(build);
				partsFor = build.id;
			}
			go('parts');
		} else if (step === 'parts') {
			nameError = name.trim() === '' ? 'Give the bike a name.' : null;
			riddenError =
				parseDistance(ridden, units) === null
					? `Enter a distance in ${unit}, or leave it empty.`
					: null;
			if (nameError !== null || riddenError !== null) {
				window.scrollTo({ top: 0 });
				return;
			}
			const fresh = setupRules(parts, data.templates, data.types, units);
			const before = new Map(rules.map((r) => [r.key, r.selected]));
			rules = fresh.map((r) => ({ ...r, selected: before.get(r.key) ?? true }));
			go('reminders');
		} else {
			void create();
		}
	}

	function go(to: (typeof steps)[number]): void {
		step = to;
		window.scrollTo({ top: 0 });
	}

	function back(): void {
		error = null;
		go(steps[Math.max(stepIndex - 1, 0)] ?? 'type');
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
		type: 'What kind of bike?',
		parts: 'Check the parts',
		reminders: 'Reminders'
	} as const;
	const title = $derived(titles[step]);
	const heading = 'px-4 pb-2 text-small font-medium text-muted-foreground';
	const line =
		'flex cursor-pointer items-center gap-3.5 px-4 py-2.5 hover:bg-raised desktop:min-h-row-dense!';
	const field =
		'min-w-0 flex-1 bg-transparent text-right font-semibold outline-none placeholder:font-normal placeholder:text-muted-foreground';
</script>

<svelte:head>
	<title>{title}</title>
</svelte:head>

<main class="mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7 pb-6 lg:pt-5">
	<PageHeader
		{title}
		back={step === 'type'
			? { href: resolve('/(app)'), label: 'Garage' }
			: { onclick: back, label: 'the step before' }}
	/>
	<div class="flex gap-1">
		{#each steps as s, i (s)}
			<span
				aria-hidden="true"
				class={cn('h-1 flex-1 rounded-full bg-track', i <= stepIndex && 'bg-foreground')}
			></span>
		{/each}
		<span class="sr-only">Step {stepIndex + 1} of {steps.length}</span>
	</div>

	<form class="flex flex-col gap-4.5 pt-1.5" onsubmit={next} novalidate>
		{#if step === 'type'}
			<fieldset>
				<legend class="px-1 pb-3 text-muted-foreground">
					We add the usual parts. Untick in the next step what your bike doesn’t have.
				</legend>
				<div class="grid grid-cols-2 gap-2 lg:grid-cols-4">
					{#each data.builds as option (option.id)}
						<label
							class={cn(
								'flex cursor-pointer flex-col rounded-xl bg-card px-3.5 pt-4 pb-3 outline-ring hover:bg-raised has-[:focus-visible]:outline-2 has-[:focus-visible]:outline-offset-2',
								buildId === option.id && 'ring-2 ring-foreground ring-inset'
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
							<BikeDrawing drawing={option.bike_type} parts={[]} />
							<span class="pt-2.5 leading-snug font-semibold">{option.name}</span>
							<span class="text-small text-muted-foreground">
								{option.parts.filter((p) => !p.optional).length} parts
							</span>
						</label>
					{/each}
				</div>
			</fieldset>
			<div class="segments">
				<ComingSoonRow
					icon={PlusCircleIcon}
					title="Start without parts"
					note="Build it up piece by piece"
				/>
			</div>
		{:else if step === 'parts'}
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
						class="flex items-center gap-4 px-4 -outline-offset-2 outline-ring focus-within:outline-2"
					>
						<span>
							<span class="block font-medium">Already ridden</span>
							<span class="block text-small text-muted-foreground">Counts for every part</span>
						</span>
						<input
							inputmode="numeric"
							autocomplete="off"
							placeholder="0"
							bind:value={ridden}
							aria-invalid={riddenError === null ? undefined : true}
							aria-describedby="ridden-hint"
							class={field}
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
			<p class="px-4 text-small text-muted-foreground">
				Untick what your bike doesn’t have; parts on an unticked wheel go with it. You can name the
				exact models later.
			</p>
			{#each groups as group (group.key)}
				<section aria-labelledby={`group-${group.key}`}>
					<h2 id={`group-${group.key}`} class={heading}>{group.label}</h2>
					<ul class="segments">
						{#each group.parts as part (part.path)}
							{const added = $derived(isAdded(part, parts))}
							{const blocked = $derived(part.selected && !added)}
							<li class="grid overflow-hidden desktop:min-h-row-dense">
								<label
									class={cn(
										line,
										blocked && 'cursor-default text-muted-foreground hover:bg-transparent'
									)}
								>
									<PartIcon type={part.type} />
									<span class="flex-1 font-medium">{part.name}</span>
									{#if part.subtype !== null}
										<span class="text-small text-muted-foreground">
											{part.subtype === 'rigid' ? 'Rigid' : 'Air'}
										</span>
									{/if}
									<input
										type="checkbox"
										bind:checked={part.selected}
										disabled={blocked}
										class="size-5.5 flex-none accent-foreground"
									/>
								</label>
							</li>
						{/each}
					</ul>
				</section>
			{/each}
		{:else}
			<p class="px-4 text-muted-foreground">
				Intervals from the makers’ service guides. We email you when one is due.
			</p>
			{#if rules.length === 0}
				<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">
					No reminders for these parts.
				</p>
			{:else}
				<ul class="segments">
					{#each rules as rule (rule.key)}
						<li class="grid overflow-hidden desktop:min-h-row-dense">
							<label class={line}>
								<span class="flex min-w-0 flex-1 flex-col">
									<span class="font-medium">{rule.title}</span>
									<span class="text-small text-muted-foreground">
										{rule.subject ?? name.trim()}
									</span>
								</span>
								<input
									type="checkbox"
									bind:checked={rule.selected}
									class="size-5.5 flex-none accent-foreground"
								/>
							</label>
						</li>
					{/each}
				</ul>
			{/if}
		{/if}
		{#if error !== null}
			<FormError message={error} />
		{/if}

		<div
			class="sticky bottom-[calc(var(--token-size-nav-bar)+env(safe-area-inset-bottom))] -mx-4 bg-background px-4 py-3 lg:bottom-0"
		>
			<Button type="submit" size="lg" class="w-full lg:w-auto lg:min-w-64" loading={saving}>
				{#if step === 'reminders'}
					<CheckIcon aria-hidden="true" />{`Add bike with ${String(addedCount)} parts`}
				{:else}
					Continue
				{/if}
			</Button>
		</div>
	</form>
</main>
