<!--
  Parts and reminders of a new bike on a wide screen: a line for each part with
  the day it was mounted and what to be reminded of. Days open in a small window.
-->
<script lang="ts">
	import type { BikeSetup } from '#lib/bike-setup.svelte.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { UnitSystem } from '#lib/format.js';
	import {
		groupParts,
		isAdded,
		type SetupPart,
		type SetupRule,
		type UsualStart
	} from '#lib/setup.js';
	import { cn } from '#lib/utils.js';
	import LastServiceButton from './last-service-button.svelte';
	import StartButton from './start-button.svelte';

	let {
		setup,
		usual,
		bike,
		units,
		onhover
	}: {
		setup: BikeSetup;
		usual: UsualStart;
		/** The bike's name, for reminders of its own. */
		bike: string;
		units: UnitSystem;
		/** Path of the part under the pointer, `null` when it leaves. */
		onhover: (path: string | null) => void;
	} = $props();

	const uid = $props.id();
	const groups = $derived(groupParts(setup.parts));
	const ofBike = $derived(setup.rules.filter((rule) => rule.part === null));
	const all = $derived(setup.rules.length > 0 && setup.ticked === setup.rules.length);

	function rulesOf(part: SetupPart): SetupRule[] {
		return setup.rules.filter((rule) => rule.part === part.path);
	}

	const columns =
		'grid grid-cols-[minmax(11rem,2fr)_7rem_minmax(0,3fr)] items-start gap-x-3 px-2.5';
	const check = 'size-5 flex-none accent-foreground';
	const line = 'flex min-h-touch items-center gap-3 desktop:min-h-table-row';
	const dayButton = '-ml-2 px-2 desktop:h-8 desktop:min-h-0 desktop:px-2';
</script>

{#snippet reminder(rule: SetupRule, subject: string)}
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
			<LastServiceButton
				bind:rule={() => rule, () => undefined}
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
							{#each rulesOf(part) as rule (rule.key)}
								{@render reminder(rule, part.name)}
							{/each}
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
						{@render reminder(rule, bike)}
					{/each}
				</div>
			</div>
		</section>
	{/if}
</section>
