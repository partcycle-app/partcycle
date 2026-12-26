<!--
  Parts and reminders of a new bike on a wide screen: a line for each part with
  the day it was mounted and what to be reminded of. Days open below the line.
-->
<script lang="ts">
	import { CaretDownIcon } from 'phosphor-svelte';
	import type { BikeSetup } from '#lib/bike-setup.svelte.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { startOfDay } from '#lib/day.js';
	import { formatShortDate, type UnitSystem } from '#lib/format.js';
	import {
		groupParts,
		isAdded,
		lastServiceProblem,
		mountedDay,
		startProblem,
		type SetupPart,
		type SetupRule
	} from '#lib/setup.js';
	import { cn } from '#lib/utils.js';
	import LastService from './last-service.svelte';
	import PartStart from './part-start.svelte';

	let {
		setup,
		usual,
		bike,
		units,
		onhover
	}: {
		setup: BikeSetup;
		/** Since when parts without a day of their own count, e.g. "First ride". */
		usual: string;
		/** The bike's name, for reminders of its own. */
		bike: string;
		units: UnitSystem;
		/** Path of the part under the pointer, `null` when it leaves. */
		onhover: (path: string | null) => void;
	} = $props();

	const uid = $props.id();
	const now = new Date();

	/** Path of the part, or key of the reminder, whose day is open. */
	let open = $state<string | null>(null);

	const groups = $derived(groupParts(setup.parts));
	const ofBike = $derived(setup.rules.filter((rule) => rule.part === null));
	const all = $derived(setup.rules.length > 0 && setup.ticked === setup.rules.length);

	function day(value: string, empty: string): string {
		const date = startOfDay(value);
		return Number.isNaN(date.getTime()) ? empty : formatShortDate(date, now);
	}

	function toggle(key: string): void {
		open = open === key ? null : key;
	}

	function rulesOf(part: SetupPart): SetupRule[] {
		return setup.rules.filter((rule) => rule.part === part.path);
	}

	const columns =
		'grid grid-cols-[minmax(11rem,2fr)_7rem_minmax(0,3fr)] items-start gap-x-3 px-2.5';
	const check = 'size-5 flex-none accent-foreground';
	const line = 'flex min-h-touch items-center gap-3 desktop:min-h-table-row';
	const dayButton =
		'-ml-2 flex-none gap-1 px-2 font-normal text-muted-foreground desktop:h-8 desktop:min-h-0 desktop:px-2';
</script>

{#snippet reminder(rule: SetupRule, subject: string)}
	{const last = $derived(day(rule.lastService, 'Never'))}
	{const wrong = $derived(lastServiceProblem(rule, now) !== null)}
	{const expanded = $derived(rule.selected && (open === rule.key || wrong))}
	{const id = $derived(`${uid}-${rule.key}`)}
	<div class={line}>
		<label class="flex min-w-0 flex-1 cursor-pointer items-center gap-3 self-stretch">
			<input
				type="checkbox"
				aria-label={`${rule.title} ${subject}`}
				bind:checked={rule.selected}
				class={check}
			/>
			<span class={cn('min-w-0', !rule.selected && 'text-muted-foreground')}>{rule.title}</span>
		</label>
		{#if rule.selected}
			<Button
				variant="ghost"
				class={cn(dayButton, '-mr-2')}
				aria-expanded={expanded}
				aria-controls={`${id}-last`}
				aria-label={`${rule.title}, ${subject}, last service: ${last}. Change`}
				onclick={() => {
					toggle(rule.key);
				}}
			>
				<span class={cn(rule.lastService !== '' && 'font-medium text-foreground')}>{last}</span>
				<CaretDownIcon aria-hidden="true" class={cn('size-4', expanded && 'rotate-180')} />
			</Button>
		{/if}
	</div>
	{#if expanded}
		<div id={`${id}-last`} class="flex flex-col gap-2 pt-1 pb-3">
			<LastService bind:rule={() => rule, () => undefined} hintId={`${id}-hint`} />
		</div>
	{/if}
{/snippet}

<section aria-labelledby={`${uid}-parts`} class="flex flex-col gap-2">
	<div class="flex items-center gap-3 pl-2.5">
		<h2 id={`${uid}-parts`} class="flex-none text-lead font-semibold">Parts</h2>
		<p class="min-w-0 flex-1 text-muted-foreground">
			Untick what your bike doesn’t have; parts on an unticked wheel go with it.
		</p>
		{#if setup.rules.length > 0}
			<Button
				variant="tonal"
				class="flex-none"
				onclick={() => {
					const to = !all;
					for (const rule of setup.rules) {
						rule.selected = to;
					}
				}}
			>
				{all ? 'Clear all reminders' : 'Select all reminders'}
			</Button>
		{/if}
	</div>

	<div aria-hidden="true" class={cn(columns, 'text-muted-foreground')}>
		<span>Part</span>
		<span>Mounted</span>
		<span class="flex justify-between"><span>Remind me</span><span>Last service</span></span>
	</div>

	{#each groups as group (group.key)}
		<section aria-labelledby={`${uid}-${group.key}`} class="pt-2">
			<h3 id={`${uid}-${group.key}`} class="px-2.5 pb-1 font-semibold">{group.label}</h3>
			<ul>
				{#each group.parts as part (part.path)}
					{const added = $derived(isAdded(part, setup.parts))}
					{const blocked = $derived(part.selected && !added)}
					{const mounted = $derived(day(mountedDay(part, setup.parts), usual))}
					{const wrong = $derived(added && startProblem(part, units, now) !== null)}
					{const expanded = $derived(added && (open === part.path || wrong))}
					{const id = $derived(`${uid}-${part.path}`)}
					<li
						class={cn(columns, 'rounded-md hover:bg-card')}
						onmouseenter={() => {
							onhover(part.path);
						}}
						onmouseleave={() => {
							onhover(null);
						}}
					>
						<label class={cn(line, blocked ? 'cursor-default' : 'cursor-pointer')}>
							<input
								type="checkbox"
								aria-label={part.name}
								bind:checked={part.selected}
								disabled={blocked}
								class={check}
							/>
							<PartIcon type={part.type} class="size-5 flex-none" />
							<span class={cn('min-w-0 font-medium', !added && 'text-muted-foreground')}>
								{part.name}
							</span>
							{#if part.subtype !== null}
								<span class="text-muted-foreground">
									{part.subtype === 'rigid' ? 'Rigid' : 'Air'}
								</span>
							{/if}
						</label>
						<div class={line}>
							{#if added}
								<Button
									variant="ghost"
									class={dayButton}
									aria-expanded={expanded}
									aria-controls={`${id}-start`}
									aria-label={`${part.name}, mounted: ${mounted}. Change`}
									onclick={() => {
										toggle(part.path);
									}}
								>
									<span class={cn(part.mountedOn !== '' && 'font-medium text-foreground')}>
										{mounted}
									</span>
									<CaretDownIcon
										aria-hidden="true"
										class={cn('size-4', expanded && 'rotate-180')}
									/>
								</Button>
							{/if}
						</div>
						<div class="min-w-0">
							{#each rulesOf(part) as rule (rule.key)}
								{@render reminder(rule, part.name)}
							{/each}
						</div>
						{#if expanded}
							<div id={`${id}-start`} class="col-span-full flex max-w-md flex-col gap-2 pt-1 pb-3">
								<PartStart bind:part={() => part, () => undefined} hintId={`${id}-hint`} {units} />
							</div>
						{/if}
					</li>
				{/each}
			</ul>
		</section>
	{/each}

	{#if ofBike.length > 0}
		<section aria-labelledby={`${uid}-bike`} class="pt-2">
			<h3 id={`${uid}-bike`} class="px-2.5 pb-1 font-semibold">Whole bike</h3>
			<div class={columns}>
				<div class="col-start-3 min-w-0">
					{#each ofBike as rule (rule.key)}
						{@render reminder(rule, bike)}
					{/each}
				</div>
			</div>
		</section>
	{/if}
</section>
