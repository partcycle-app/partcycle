<!--
  The parts of a build to tick, by group, each with its brand and model and the
  day it was mounted.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import type { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { groupParts, isAdded, suspensionLabel, type UsualStart } from '#lib/bikes/setup.js';
	import { cn } from '#lib/utils.js';
	import MakeSheet from './make-sheet.svelte';
	import StartButton from './start-button.svelte';

	let {
		setup,
		usual,
		units
	}: {
		setup: BikeSetup;
		usual: UsualStart;
		units: UnitSystem;
	} = $props();

	const uid = $props.id();
	const parts = $derived(setup.parts);
	const groups = $derived(groupParts(parts));

	/** Path of the part whose brand and model are edited. */
	let editing = $state<string | null>(null);
	const lines = $derived(
		groups.flatMap((group) => group.parts).filter((part) => isAdded(part, parts))
	);
	const at = $derived(lines.findIndex((part) => part.path === editing));
	const edited = $derived(lines[at]);

	const idOf = (path: string): string => `${uid}-${path}`;

	async function close(): Promise<void> {
		const path = editing;
		editing = null;
		await tick();
		if (path !== null) {
			// The keyboard goes on at the part that was last.
			document.getElementById(`${idOf(path)}-make`)?.focus();
		}
	}
	const heading = 'px-4 pb-2 text-small font-medium text-muted-foreground';
	const line =
		'flex min-w-0 flex-1 cursor-pointer items-center gap-3.5 self-stretch py-2.5 pl-4 text-left';
</script>

{#each groups as group (group.key)}
	<section aria-labelledby={`group-${group.key}`}>
		<h2 id={`group-${group.key}`} class={heading}>{group.label}</h2>
		<ul class="segments">
			{#each group.parts as part (part.path)}
				{const added = $derived(isAdded(part, parts))}
				{const blocked = $derived(part.selected && !added)}
				{const id = $derived(idOf(part.path))}
				{const suspension = $derived(suspensionLabel(part))}
				{const made = $derived(setup.makeOf(part))}
				<li class="grid grid-cols-1 overflow-hidden desktop:min-h-row-dense">
					<div
						class={cn(
							'flex min-h-row items-center hover:bg-raised desktop:min-h-row-dense',
							blocked && 'hover:bg-transparent'
						)}
					>
						{#if added}
							<button
								type="button"
								id={`${id}-make`}
								aria-label={`Brand and model, ${part.name}: ${made === '' ? 'none' : made}. Change`}
								onclick={() => (editing = part.path)}
								class={cn(line, 'rounded-[inherit] -outline-offset-2')}
							>
								<PartIcon type={part.type} />
								<span class="min-w-0 flex-1">
									<span class="block font-medium">
										{part.name}
										{#if suspension !== null}
											<span class="text-small font-normal text-muted-foreground">{suspension}</span>
										{/if}
									</span>
									<span
										class={cn(
											'block text-small wrap-anywhere',
											made === '' && 'text-muted-foreground'
										)}
									>
										{made === '' ? 'Add brand and model' : made}
									</span>
								</span>
							</button>
						{:else}
							<label for={id} class={cn(line, blocked && 'cursor-default text-muted-foreground')}>
								<PartIcon type={part.type} />
								<span class="min-w-0 flex-1 font-medium">{part.name}</span>
								{#if suspension !== null}
									<span class="text-small text-muted-foreground">{suspension}</span>
								{/if}
							</label>
						{/if}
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

{#if edited !== undefined}
	<MakeSheet
		{setup}
		part={edited}
		next={lines[at + 1] ?? null}
		onnext={() => (editing = lines[at + 1]?.path ?? null)}
		onclose={() => void close()}
	/>
{/if}
