<!-- The suggested reminders to tick, each with the day of the last service. -->
<script lang="ts">
	import { CaretDownIcon } from 'phosphor-svelte';
	import FormError from '#lib/components/app/form-error.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { startOfDay, toDayInput } from '#lib/day.js';
	import { formatShortDate } from '#lib/format.js';
	import { lastServiceProblem, type SetupRule } from '#lib/setup.js';
	import { cn } from '#lib/utils.js';

	/** `rules` is the page's own state: ticking changes it. */
	let { rules = $bindable(), bike }: { rules: SetupRule[]; bike: string } = $props();

	const uid = $props.id();
	const now = new Date();
	const today = toDayInput(now);

	/** Key of the rule whose last service is open. */
	let open = $state<string | null>(null);

	function from(value: string): string {
		const date = startOfDay(value);
		return Number.isNaN(date.getTime()) ? 'Never' : formatShortDate(date, now);
	}
</script>

{#if rules.length === 0}
	<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">No reminders for these parts.</p>
{:else}
	<ul class="segments">
		{#each rules as rule (rule.key)}
			{const subject = $derived(rule.subject ?? bike)}
			{const wrong = $derived(lastServiceProblem(rule, now))}
			{const expanded = $derived(rule.selected && (open === rule.key || wrong !== null))}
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
						<Button
							variant="ghost"
							class="flex-none gap-1 px-3 font-normal text-muted-foreground"
							aria-expanded={expanded}
							aria-controls={`${id}-last`}
							aria-label={`${rule.title}, ${subject}, last service: ${from(rule.lastService)}. Change`}
							onclick={() => (open = open === rule.key ? null : rule.key)}
						>
							<span class={cn(rule.lastService !== '' && 'font-medium text-foreground')}>
								{from(rule.lastService)}
							</span>
							<CaretDownIcon aria-hidden="true" class={cn('size-4', expanded && 'rotate-180')} />
						</Button>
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
				{#if expanded}
					<div id={`${id}-last`} class="flex flex-col gap-2 px-4 pt-1 pb-4">
						<label
							class="flex min-h-touch items-center gap-4 rounded-md bg-raised px-4 -outline-offset-2 outline-ring focus-within:outline-2"
						>
							<span class="font-medium">Last service</span>
							<input
								type="date"
								max={today}
								bind:value={rule.lastService}
								aria-invalid={wrong === null ? undefined : true}
								aria-describedby={`${id}-hint`}
								class="ml-auto self-stretch bg-transparent font-semibold outline-none"
							/>
						</label>
						{#if wrong !== null}
							<FormError id={`${id}-hint`} message={wrong} />
						{:else}
							<p id={`${id}-hint`} class="text-small text-muted-foreground">
								The reminder counts from that day. Leave it empty if you don’t know: then all the
								part has ridden counts.
							</p>
						{/if}
					</div>
				{/if}
			</li>
		{/each}
	</ul>
{/if}
