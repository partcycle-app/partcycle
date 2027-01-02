<!--
  Parts and reminders of a new bike on a wide screen: a line for each part with
  its brand and model, typed right there, the day it was mounted and what to be
  reminded of. The last two open in a small window.
-->
<script lang="ts">
	import type { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { groupParts, isAdded, suspensionLabel, type UsualStart } from '#lib/bikes/setup.js';
	import { cn } from '#lib/utils.js';
	import type { Make } from '#lib/parts/make.js';
	import MakeCell from './make-cell.svelte';
	import RemindField from './remind-field.svelte';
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
	const ofBike = $derived(setup.rulesOf(null));

	/** The part whose brand and model are edited, and the field to start in. */
	let editing = $state.raw<{ path: string; field: keyof Make } | null>(null);

	/** Goes on to the part after `path`, or before it, as the lines are in order. */
	function step(path: string, by: 1 | -1): boolean {
		const lines = groups.flatMap((group) => group.parts).filter((p) => isAdded(p, setup.parts));
		const to = lines[lines.findIndex((p) => p.path === path) + by];
		if (to === undefined) {
			return false;
		}
		editing = { path: to.path, field: by === 1 ? 'brand' : 'model' };
		return true;
	}

	const columns =
		'grid grid-cols-[10.75rem_minmax(0,1fr)_6rem_minmax(0,1.06fr)] items-start gap-x-3 px-2.5 2xl:grid-cols-[12.5rem_minmax(0,1fr)_6.5rem_minmax(0,1.06fr)]';
	const check = 'size-5 flex-none accent-foreground';
	const line = 'flex min-h-touch items-center gap-3 desktop:min-h-table-row';
	const dayButton = '-ml-2 px-2 desktop:h-8 desktop:min-h-0 desktop:px-2';
</script>

<section aria-labelledby={`${uid}-parts`} class="flex flex-col gap-2">
	<div class="flex items-center gap-3 pl-2.5">
		<h2 id={`${uid}-parts`} class="flex-none text-lead font-semibold">Parts</h2>
		<p class="min-w-0 flex-1 text-muted-foreground">
			Untick what your bike doesn’t have; parts on an unticked wheel go with it.
		</p>
		{#if setup.usual.length > 0}
			<Button
				variant="tonal"
				class="flex-none"
				onclick={() => {
					if (setup.usualTicked) {
						setup.untickAll();
					} else {
						setup.tickUsual();
					}
				}}
			>
				{setup.usualTicked ? 'Clear all reminders' : 'Select the usual reminders'}
			</Button>
		{/if}
	</div>

	<div aria-hidden="true" class={cn(columns, 'text-muted-foreground')}>
		<span>Part</span>
		<span class="pl-3">Brand and model</span>
		<span>Mounted</span>
		<span class="pl-3">Remind me</span>
	</div>

	{#each groups as group (group.key)}
		<section aria-labelledby={`${uid}-${group.key}`} class="pt-2">
			<h3 id={`${uid}-${group.key}`} class="px-2.5 pb-1 font-semibold">{group.label}</h3>
			<ul>
				{#each group.parts as part (part.path)}
					{const added = $derived(isAdded(part, setup.parts))}
					{const blocked = $derived(part.selected && !added)}
					{const field = $derived(editing?.path === part.path ? editing.field : null)}
					{const suspension = $derived(suspensionLabel(part))}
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
							{#if suspension !== null}
								<span class="text-muted-foreground">{suspension}</span>
							{/if}
						</label>
						<!-- Where it is narrow, the fields need the room of the day, too. -->
						<div class={cn(line, 'min-w-0', field !== null && 'max-2xl:col-span-2')}>
							{#if added}
								<MakeCell
									{setup}
									{part}
									editing={field}
									onedit={(to: keyof Make | null) => {
										if (to !== null) {
											editing = { path: part.path, field: to };
										} else if (editing?.path === part.path) {
											editing = null;
										}
									}}
									onstep={(by: 1 | -1) => step(part.path, by)}
								/>
							{/if}
						</div>
						<div class={cn(line, field !== null && 'max-2xl:hidden')}>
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
						<div class={line}>
							{#if added && setup.servicesOf(part).length > 0}
								<RemindField {setup} {part} subject={part.name} />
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
				<div class={cn(line, 'col-start-4')}>
					<RemindField {setup} part={null} subject={bike === '' ? 'Whole bike' : bike} />
				</div>
			</div>
		</section>
	{/if}
</section>
