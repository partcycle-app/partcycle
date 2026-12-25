<!-- The parts of a build to tick, by group. -->
<script lang="ts">
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { groupParts, isAdded, type SetupPart } from '#lib/setup.js';
	import { cn } from '#lib/utils.js';

	/** `parts` is the page's own state: ticking changes it. */
	let { parts = $bindable() }: { parts: SetupPart[] } = $props();

	const groups = $derived(groupParts(parts));
	const heading = 'px-4 pb-2 text-small font-medium text-muted-foreground';
	const line =
		'flex cursor-pointer items-center gap-3.5 px-4 py-2.5 hover:bg-raised desktop:min-h-row-dense!';
</script>

{#each groups as group (group.key)}
	<section aria-labelledby={`group-${group.key}`}>
		<h2 id={`group-${group.key}`} class={heading}>{group.label}</h2>
		<ul class="segments">
			{#each group.parts as part (part.path)}
				{const added = $derived(isAdded(part, parts))}
				{const blocked = $derived(part.selected && !added)}
				<li class="grid overflow-hidden desktop:min-h-row-dense">
					<label
						class={cn(line, blocked && 'cursor-default text-muted-foreground hover:bg-transparent')}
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
