<!-- The parts of a build to tick, by group, each with the day it was mounted. -->
<script lang="ts">
	import { CaretDownIcon } from 'phosphor-svelte';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { startOfDay } from '#lib/day.js';
	import { formatShortDate, type UnitSystem } from '#lib/format.js';
	import { groupParts, isAdded, mountedDay, startProblem, type SetupPart } from '#lib/setup.js';
	import { cn } from '#lib/utils.js';
	import PartStart from './part-start.svelte';

	/** `parts` is the page's own state: ticking changes it. */
	let {
		parts = $bindable(),
		usual,
		units
	}: {
		parts: SetupPart[];
		/** Since when parts without a day of their own count, e.g. "First ride". */
		usual: string;
		units: UnitSystem;
	} = $props();

	const uid = $props.id();
	const now = new Date();

	/** Path of the part whose start is open. */
	let open = $state<string | null>(null);

	function day(value: string): string {
		const date = startOfDay(value);
		return Number.isNaN(date.getTime()) ? usual : formatShortDate(date, now);
	}

	const groups = $derived(groupParts(parts));
	const heading = 'px-4 pb-2 text-small font-medium text-muted-foreground';
	const line = 'flex min-w-0 flex-1 cursor-pointer items-center gap-3.5 self-stretch py-2.5 pl-4';
</script>

{#each groups as group (group.key)}
	<section aria-labelledby={`group-${group.key}`}>
		<h2 id={`group-${group.key}`} class={heading}>{group.label}</h2>
		<ul class="segments">
			{#each group.parts as part (part.path)}
				{const added = $derived(isAdded(part, parts))}
				{const blocked = $derived(part.selected && !added)}
				{const wrong = $derived(added ? startProblem(part, units, now) : null)}
				{const expanded = $derived(added && (open === part.path || wrong !== null))}
				{const mounted = $derived(mountedDay(part, parts))}
				{const id = $derived(`${uid}-${part.path}`)}
				<li class="grid grid-cols-1 overflow-hidden desktop:min-h-row-dense">
					<div
						class={cn(
							'flex min-h-row items-center hover:bg-raised desktop:min-h-row-dense',
							blocked && 'hover:bg-transparent'
						)}
					>
						<label for={id} class={cn(line, blocked && 'cursor-default text-muted-foreground')}>
							<PartIcon type={part.type} />
							<span class="min-w-0 flex-1 font-medium">{part.name}</span>
							{#if part.subtype !== null}
								<span class="text-small text-muted-foreground">
									{part.subtype === 'rigid' ? 'Rigid' : 'Air'}
								</span>
							{/if}
						</label>
						{#if added}
							<Button
								variant="ghost"
								class="flex-none gap-1 px-3 font-normal text-muted-foreground"
								aria-expanded={expanded}
								aria-controls={`${id}-start`}
								aria-label={`${part.name}, mounted: ${mounted === '' ? usual : day(mounted)}. Change`}
								onclick={() => (open = open === part.path ? null : part.path)}
							>
								<span class={cn(part.mountedOn !== '' && 'font-medium text-foreground')}>
									{mounted === '' ? usual : day(mounted)}
								</span>
								<CaretDownIcon aria-hidden="true" class={cn('size-4', expanded && 'rotate-180')} />
							</Button>
						{/if}
						<label for={id} class="flex cursor-pointer items-center self-stretch pr-4 pl-1">
							<input
								{id}
								type="checkbox"
								aria-label={part.name}
								bind:checked={part.selected}
								disabled={blocked}
								class="size-5.5 flex-none accent-foreground"
							/>
						</label>
					</div>
					{#if expanded}
						<div id={`${id}-start`} class="flex flex-col gap-2 px-4 pt-1 pb-4">
							<PartStart bind:part={() => part, () => undefined} hintId={`${id}-hint`} {units} />
						</div>
					{/if}
				</li>
			{/each}
		</ul>
	</section>
{/each}
