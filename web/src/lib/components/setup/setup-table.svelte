<!--
  Parts and reminders of a new bike on a wide screen: a line for each part with
  the day it was mounted and what to be reminded of. Days open in a small window.
-->
<script lang="ts">
	import { PencilSimpleIcon, PlusIcon } from 'phosphor-svelte';
	import type { BikeSetup } from '#lib/bike-setup.svelte.js';
	import SourceMark from '#lib/components/bike/source-mark.svelte';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { UnitSystem } from '#lib/format.js';
	import { groupParts, isAdded, type SetupPart, type UsualStart } from '#lib/setup.js';
	import type { SetupRule } from '#lib/setup-rules.js';
	import {
		addReminderId,
		changeReminderId,
		type SetupReminding
	} from '#lib/setup-reminding.svelte.js';
	import { cn } from '#lib/utils.js';
	import LastServiceButton from './last-service-button.svelte';
	import StartButton from './start-button.svelte';

	let {
		setup,
		reminding,
		usual,
		bike,
		units,
		onhover
	}: {
		setup: BikeSetup;
		/** Opens the page for one reminder. */
		reminding: SetupReminding;
		usual: UsualStart;
		/** The bike's name, for reminders of its own. */
		bike: string;
		units: UnitSystem;
		/** Path of the part under the pointer, `null` when it leaves. */
		onhover: (path: string | null) => void;
	} = $props();

	const uid = $props.id();
	const groups = $derived(groupParts(setup.parts));
	const ofBike = $derived(setup.rulesOf(null));

	const columns =
		'grid grid-cols-[minmax(11rem,2fr)_7rem_minmax(0,3fr)_2rem] items-start gap-x-3 px-2.5';
	const check = 'size-5 flex-none accent-foreground';
	const line = 'flex min-h-touch items-center gap-3 desktop:min-h-table-row';
	const iconButton = 'flex-none text-muted-foreground desktop:size-8 desktop:min-h-0';
	const dayButton = '-ml-2 px-2 desktop:h-8 desktop:min-h-0 desktop:px-2';
</script>

{#snippet reminder(rule: SetupRule, part: SetupPart | null)}
	{const subject = $derived(part?.name ?? bike)}
	{const title = $derived(setup.titleOf(rule))}
	<div class={line}>
		<label class="flex min-w-0 flex-1 cursor-pointer items-center gap-3 self-stretch">
			<input
				type="checkbox"
				aria-label={`${title} ${subject}`}
				bind:checked={
					() => rule.selected,
					(selected) => {
						setup.tick(rule, selected);
					}
				}
				class={check}
			/>
			<span
				class={cn('flex min-w-0 items-center gap-1', !rule.selected && 'text-muted-foreground')}
			>
				<SourceMark source={rule.reminder.source} />
				<span class="min-w-0">{title}</span>
			</span>
		</label>
		{#if rule.selected}
			{#if part !== null}
				<Button
					id={changeReminderId(rule)}
					variant="ghost"
					size="icon"
					aria-label={`Change reminder: ${title}, ${subject}`}
					class={iconButton}
					onclick={() => {
						reminding.open(part, rule);
					}}
				>
					<PencilSimpleIcon class="size-4" aria-hidden="true" />
				</Button>
			{/if}
			<LastServiceButton
				bind:rule={() => rule, () => undefined}
				{title}
				{subject}
				class={cn(dayButton, '-mr-2')}
			/>
		{/if}
	</div>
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
					setup.tickAll(!setup.allTicked);
				}}
			>
				{setup.allTicked ? 'Clear all reminders' : 'Select all reminders'}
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
								<StartButton
									bind:part={() => part, () => undefined}
									parts={setup.parts}
									{usual}
									{units}
									class={dayButton}
								/>
							{/if}
						</div>
						<div class="min-w-0">
							{#each setup.rulesOf(part) as rule (rule.key)}
								{@render reminder(rule, part)}
							{/each}
						</div>
						<div class={line}>
							{#if added && setup.kindsFor(part).length > 0}
								<Button
									id={addReminderId(part)}
									variant="ghost"
									size="icon"
									aria-label={`Add reminder, ${part.name}`}
									title="Add reminder"
									class={iconButton}
									onclick={() => {
										reminding.open(part, null);
									}}
								>
									<PlusIcon class="size-4" aria-hidden="true" />
								</Button>
							{/if}
						</div>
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
						{@render reminder(rule, null)}
					{/each}
				</div>
			</div>
		</section>
	{/if}
</section>
