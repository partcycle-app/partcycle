<!-- The parts of a build to tick, by group, each with the day it was mounted. -->
<script lang="ts">
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { groupParts, isAdded, type SetupPart, type UsualStart } from '#lib/bikes/setup.js';
	import { cn } from '#lib/utils.js';
	import StartButton from './start-button.svelte';

	/** `parts` is the page's own state: ticking changes it. */
	let {
		parts = $bindable(),
		usual,
		units
	}: {
		parts: SetupPart[];
		usual: UsualStart;
		units: UnitSystem;
	} = $props();

	const uid = $props.id();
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
							<StartButton
								bind:part={() => part, () => undefined}
								{parts}
								{usual}
								{units}
								class="px-3"
							/>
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
				</li>
			{/each}
		</ul>
	</section>
{/each}
