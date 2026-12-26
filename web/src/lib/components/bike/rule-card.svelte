<!--
	A service rule of a part. Opened, it lists the intervals it can use, the
	manufacturer's, ours and the user's own, and switches between them.
	`filled`: the most urgent job, in amber.
-->
<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import {
		ArrowSquareOutIcon,
		BellIcon,
		CaretDownIcon,
		FactoryIcon,
		LightbulbIcon,
		PencilSimpleIcon,
		UserIcon,
		WarningIcon
	} from 'phosphor-svelte';
	import { untrack } from 'svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { showDone } from '#lib/components/sheet/done.js';
	import { StatusChip } from '#lib/components/status/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { formatShortDate, type UnitSystem } from '#lib/format.js';
	import { ruleAction, ruleDetail, statusOf, taskTitle, type TaskAction } from '#lib/garage.js';
	import { ruleInterval } from '#lib/part.js';
	import {
		creditOf,
		guidanceText,
		keepActive,
		newerGuidance,
		ruleChoices,
		ruleEvery,
		ruleScale,
		sourceLabels,
		switchedText,
		undoChange,
		type Choice,
		type IntervalSource
	} from '#lib/rule-card.js';
	import type { WaxOnChain } from '#lib/products.js';
	import { canPushBack } from '#lib/service.js';
	import { cn } from '#lib/utils.js';
	import RuleScale from './rule-scale.svelte';

	let {
		rule,
		partName,
		action,
		wax = null,
		units,
		now,
		filled = false,
		logHref,
		pushBackHref,
		onlog,
		onpushback,
		onown
	}: {
		rule: components['schemas']['ServiceRule'];
		partName: string;
		/** What settles the rule. */
		action: TaskAction;
		/** What a chain runs on now. */
		wax?: WaxOnChain | null;
		units: UnitSystem;
		now: Date;
		filled?: boolean;
		logHref: string;
		pushBackHref: string;
		/** Opens the form in place instead of its sheet. */
		onlog?: (event: MouseEvent) => void;
		onpushback?: (event: MouseEvent) => void;
		/** Sets or changes the user's own interval. */
		onown: () => void;
	} = $props();

	type Body = components['schemas']['UpdateRule'];

	const id = $props.id();
	let open = $state(false);
	/** Chosen, but not saved yet. */
	let chosen = $state<IntervalSource | null>(null);
	let failure = $state<string | null>(null);

	const status = $derived(statusOf(rule));
	const title = $derived(filled ? taskTitle(rule.kind, partName) : ruleAction(rule.kind));
	const scale = $derived(ruleScale(rule, now));
	const choices = $derived(ruleChoices(rule, units));
	const newer = $derived(newerGuidance(rule));
	const credit = $derived(creditOf(rule));
	const icons = { manufacturer: FactoryIcon, partcycle: LightbulbIcon, own: UserIcon };
	const SourceIcon = $derived(icons[rule.interval_source]);

	async function save(source: IntervalSource, body: Body): Promise<void> {
		if (chosen !== null) {
			return;
		}
		const before = untrack(() => rule);
		const path = { id: before.id };
		chosen = source;
		failure = null;
		try {
			const result = await api.PATCH('/v1/service-rules/{id}', {
				params: { path },
				body
			});
			if (result.data === undefined) {
				const problem = problemOf(result);
				failure = problem.detail ?? problem.title;
				return;
			}
			const undo = undoChange(before);
			showDone({
				message: switchedText(result.data, units),
				undo:
					undo === null
						? undefined
						: () => api.PATCH('/v1/service-rules/{id}', { params: { path }, body: undo })
			});
			await refreshAll();
		} catch {
			failure = offline.detail ?? offline.title;
		} finally {
			chosen = null;
		}
	}

	const use = (source: IntervalSource): Promise<void> => save(source, { interval_source: source });

	const muted = $derived(filled ? 'text-status-due-muted' : 'text-muted-foreground');
	const strip = $derived(filled ? 'bg-status-due/12' : 'bg-raised');
</script>

{#snippet left()}
	<span class="flex-none font-semibold whitespace-nowrap">{ruleDetail(rule, units, now)}</span>
{/snippet}

{#snippet arrow()}
	<CaretDownIcon
		size={18}
		weight="bold"
		aria-hidden="true"
		class={cn('flex-none transition-transform motion-reduce:transition-none', open && 'rotate-180')}
	/>
{/snippet}

{#snippet every()}
	{const source = $derived(sourceLabels[rule.interval_source])}
	<span class={cn('text-small', muted)}>
		<span role="img" aria-label={source} title={source} class="mr-1 inline-block align-[-3px]">
			<SourceIcon size={16} weight="bold" aria-hidden="true" />
		</span>
		{ruleEvery(rule, units)}
		{#if rule.notify}
			<BellIcon
				size={14}
				weight="bold"
				role="img"
				aria-label="Email reminder on"
				class="ml-0.5 inline align-[-2px]"
			/>
		{/if}
	</span>
{/snippet}

{#snippet choice({ source, label, note, value }: Choice)}
	{const Icon = $derived(icons[source])}
	{const active = $derived(source === (chosen ?? rule.interval_source))}
	{#if value === null && source !== 'own'}
		<p class={cn('flex min-h-touch items-center gap-3 px-3 py-2', muted)}>
			<span class="w-5.5 flex-none"></span>
			<Icon size={20} aria-hidden="true" class="flex-none" />
			<span class="min-w-0 flex-1">
				<span class="block font-medium">{label}</span>
				<span class="block text-small">{note}</span>
			</span>
		</p>
	{:else if value === null}
		<button
			type="button"
			onclick={onown}
			class={cn(
				'flex min-h-touch w-full items-center gap-3 rounded-lg px-3 py-2 text-left',
				filled ? 'hover:bg-status-due/8' : 'hover:bg-raised/60'
			)}
		>
			<span class="w-5.5 flex-none"></span>
			<Icon size={20} aria-hidden="true" class="flex-none" />
			<span class="min-w-0 flex-1">
				<span class="block font-medium">{label}</span>
				<span class={cn('block text-small', muted)}>{note}</span>
			</span>
			<span class="font-semibold">Set</span>
		</button>
	{:else}
		<div class={cn('flex items-center rounded-lg', active && strip)}>
			<label
				class={cn(
					'flex min-h-touch min-w-0 flex-1 cursor-pointer items-center gap-3 rounded-lg px-3 py-2 -outline-offset-2 has-focus-visible:outline-2',
					filled ? 'outline-status-due' : 'outline-ring',
					!active && (filled ? 'hover:bg-status-due/8' : 'hover:bg-raised/60')
				)}
			>
				<input
					type="radio"
					name={`${id}-source`}
					value={source}
					checked={active}
					onchange={() => void use(source)}
					class={cn(
						'size-5.5 flex-none appearance-none rounded-full border-2 outline-none checked:border-6',
						filled ? 'border-status-due' : 'border-muted-foreground checked:border-foreground'
					)}
				/>
				<Icon size={20} aria-hidden="true" class="flex-none" />
				<span class="min-w-0 flex-1">
					<span class="block font-medium">{label}</span>
					{#if note !== ''}
						<span class={cn('block text-small', muted)}>{note}</span>
					{/if}
				</span>
				<span class="font-semibold">{value}</span>
			</label>
			{#if source === 'own'}
				<Button
					variant="ghost"
					size="icon"
					aria-label="Change your own interval"
					onclick={onown}
					class={cn('flex-none', filled && 'text-status-due hover:bg-status-due/12')}
				>
					<PencilSimpleIcon class="size-5" aria-hidden="true" />
				</Button>
			{/if}
		</div>
	{/if}
{/snippet}

<div
	class={cn('flex flex-col px-4 pt-2 pb-3.5', filled && 'bg-status-due-bg! pt-3 text-status-due')}
>
	<button
		type="button"
		aria-expanded={open}
		aria-controls={`${id}-more`}
		onclick={() => (open = !open)}
		class={cn(
			'flex min-h-touch w-full items-center gap-3 rounded-sm text-left',
			filled && 'outline-status-due desktop:gap-2'
		)}
	>
		{#if filled}
			<WarningIcon size={24} weight="bold" role="img" aria-label="Due" class="flex-none" />
		{/if}
		{#if filled}
			<!-- The value and the arrow would leave the title too little room beside it. -->
			<span class="min-w-0 flex-1">
				<span class="flex items-center gap-3">
					<span
						class="line-clamp-2 min-w-0 flex-1 text-card-title leading-tight font-semibold wrap-anywhere desktop:text-lead"
					>
						{title}
					</span>
					{@render arrow()}
				</span>
				<span class="mt-0.5 flex flex-wrap items-baseline justify-between gap-x-2">
					{@render every()}
					{@render left()}
				</span>
			</span>
		{:else}
			<span class="min-w-0 flex-1">
				<span class="block font-medium">{title}</span>
				{@render every()}
			</span>
			{#if status === 'ok'}
				{@render left()}
			{:else}
				<StatusChip
					{status}
					label={ruleDetail(rule, units, now)}
					class="flex-none text-body desktop:text-small"
				/>
			{/if}
			{@render arrow()}
		{/if}
	</button>

	{#if scale !== null}
		<div class={open ? 'mt-3' : 'mt-1.5'}>
			<RuleScale {scale} {status} {filled} icons={open} />
		</div>
	{/if}

	{#if wax !== null}
		<p class={cn('mt-2.5 text-small wrap-anywhere', muted)}>
			On the chain:
			<span class={cn('font-semibold', filled ? 'text-status-due' : 'text-foreground')}>
				{wax.name}
			</span>, since {formatShortDate(wax.since, now)}
		</p>
	{/if}

	<div id={`${id}-more`} hidden={!open} class="-mx-2 mt-3.5">
		<div role="radiogroup" aria-label={`Interval for ${title}`} class="grid gap-segment">
			{#each choices as entry (entry.source)}
				{@render choice(entry)}
			{/each}
		</div>
		{#if credit !== null}
			<!-- eslint-disable svelte/no-navigation-without-resolve -- another site -->
			<a
				href={credit.url}
				rel="external noopener noreferrer"
				target="_blank"
				class={cn(
					'flex min-h-touch items-center gap-1.5 rounded-lg px-3 text-small',
					muted,
					filled ? 'outline-status-due hover:bg-status-due/8' : 'hover:bg-raised/60'
				)}
			>
				Source: {new URL(credit.url).hostname}
				<ArrowSquareOutIcon size={16} aria-hidden="true" class="flex-none" />
			</a>
			<!-- eslint-enable svelte/no-navigation-without-resolve -->
		{/if}
	</div>

	{#if newer !== null}
		<div class={cn('mt-3.5 flex flex-col gap-2.5 rounded-lg p-3', strip)}>
			<p class="text-small">{guidanceText(newer, units)}</p>
			<div class="flex flex-wrap gap-2">
				<Button
					variant={filled ? 'due' : 'tonal'}
					class={cn('flex-1', !filled && 'bg-card')}
					disabled={chosen !== null}
					onclick={() => void use(newer.source)}
				>
					Use {ruleInterval(newer, units)}
				</Button>
				<Button
					variant="ghost"
					class={cn('flex-1', filled && 'text-status-due hover:bg-status-due/12')}
					disabled={chosen !== null}
					onclick={() => void save('own', keepActive(rule))}
				>
					Keep {ruleInterval(rule, units)}
				</Button>
			</div>
		</div>
	{/if}
	{#if failure !== null}
		<div class="mt-3"><FormError message={failure} /></div>
	{/if}

	{#if open || filled}
		<!-- eslint-disable svelte/no-navigation-without-resolve -- resolved by the caller -->
		<div class="mt-3.5 flex gap-2">
			<Button
				href={logHref}
				onclick={onlog}
				variant={filled ? 'due' : 'tonal'}
				class="flex-1"
				aria-label={`${action.label}: ${taskTitle(rule.kind, partName)}`}
			>
				{action.label}
			</Button>
			{#if canPushBack(rule)}
				<Button
					href={pushBackHref}
					onclick={onpushback}
					variant="tonal"
					class={cn(filled && 'bg-status-due/12 text-status-due hover:bg-status-due/20')}
				>
					Push back
				</Button>
			{/if}
		</div>
		<!-- eslint-enable svelte/no-navigation-without-resolve -->
	{/if}
</div>
