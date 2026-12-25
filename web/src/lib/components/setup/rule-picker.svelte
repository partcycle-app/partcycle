<!-- The suggested reminders to tick. -->
<script lang="ts">
	import type { SetupRule } from '#lib/setup.js';

	/** `rules` is the page's own state: ticking changes it. */
	let { rules = $bindable(), bike }: { rules: SetupRule[]; bike: string } = $props();

	const line =
		'flex cursor-pointer items-center gap-3.5 px-4 py-2.5 hover:bg-raised desktop:min-h-row-dense!';
</script>

{#if rules.length === 0}
	<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">No reminders for these parts.</p>
{:else}
	<ul class="segments">
		{#each rules as rule (rule.key)}
			<li class="grid overflow-hidden desktop:min-h-row-dense">
				<label class={line}>
					<span class="flex min-w-0 flex-1 flex-col">
						<span class="font-medium">{rule.title}</span>
						<span class="text-small text-muted-foreground">
							{rule.subject ?? bike}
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
