<!-- The suggested reminders to tick, each with the day of the last service. -->
<script lang="ts">
	import type { SetupRule } from '#lib/setup.js';
	import LastServiceButton from './last-service-button.svelte';

	/** `rules` is the page's own state: ticking changes it. */
	let { rules = $bindable(), bike }: { rules: SetupRule[]; bike: string } = $props();

	const uid = $props.id();
</script>

{#if rules.length === 0}
	<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">No reminders for these parts.</p>
{:else}
	<ul class="segments">
		{#each rules as rule (rule.key)}
			{const subject = $derived(rule.subject ?? bike)}
			{const id = $derived(`${uid}-${rule.key}`)}
			<li class="grid grid-cols-1 overflow-hidden desktop:min-h-row-dense">
				<div class="flex min-h-row items-center hover:bg-raised desktop:min-h-row-dense">
					<label
						for={id}
						class="flex min-w-0 flex-1 cursor-pointer flex-col justify-center self-stretch py-2.5 pl-4"
					>
						<span class="font-medium">{rule.title}</span>
						<span class="text-small text-muted-foreground">{subject}</span>
					</label>
					{#if rule.selected}
						<LastServiceButton bind:rule={() => rule, () => undefined} {subject} class="px-3" />
					{/if}
					<label for={id} class="flex cursor-pointer items-center self-stretch pr-4 pl-1">
						<input
							{id}
							type="checkbox"
							aria-label={`${rule.title} ${subject}`}
							bind:checked={rule.selected}
							class="size-5.5 flex-none accent-foreground"
						/>
					</label>
				</div>
			</li>
		{/each}
	</ul>
{/if}
