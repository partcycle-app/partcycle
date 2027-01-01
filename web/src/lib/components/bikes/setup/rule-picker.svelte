<!--
  The reminders of the added parts to tick, each with whose interval it uses
  and the day of the last service. Parts without a usual one come last.
-->
<script lang="ts">
	import { PencilSimpleIcon, PlusIcon } from 'phosphor-svelte';
	import type { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import { ServiceIcon } from '#lib/components/service-icon/index.js';
	import SourceMark from '#lib/components/service/source-mark.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { ruleAction } from '#lib/service/status.js';
	import { reminderText } from '#lib/service/reminder.js';
	import { groupParts, type SetupPart } from '#lib/bikes/setup.js';
	import type { SetupRule } from '#lib/bikes/setup-rules.js';
	import {
		addReminderId,
		changeReminderId,
		type SetupReminding
	} from '#lib/bikes/setup-reminding.svelte.js';
	import LastServiceButton from './last-service-button.svelte';

	/** `setup` is the page's own state: ticking changes it. */
	let { setup, reminding, bike }: { setup: BikeSetup; reminding: SetupReminding; bike: string } =
		$props();

	const uid = $props.id();
	const parts = $derived(groupParts(setup.added).flatMap((group) => group.parts));
	const usual = $derived(parts.filter((part) => setup.rulesOf(part).length > 0));
	const others = $derived(
		parts.filter((part) => setup.rulesOf(part).length === 0 && setup.kindsFor(part).length > 0)
	);
	const ofBike = $derived(setup.rulesOf(null));
</script>

{#snippet row(rule: SetupRule, part: SetupPart | null)}
	{const subject = $derived(part?.name ?? bike)}
	{const title = $derived(setup.titleOf(rule))}
	{const id = $derived(`${uid}-${rule.key}`)}
	<li class="grid grid-cols-1 overflow-hidden desktop:min-h-row-dense">
		<div class="flex min-h-row items-center hover:bg-raised desktop:min-h-row-dense">
			<label
				for={id}
				class="flex min-w-0 flex-1 cursor-pointer items-center gap-2 self-stretch py-2.5 pl-4 min-[400px]:gap-3"
			>
				<ServiceIcon kind={rule.reminder.kind} class="size-5 min-[400px]:size-6" />
				<span class="min-w-0">
					<span class="block font-medium">{ruleAction(rule.reminder.kind)}</span>
					<span class="block text-small text-muted-foreground">
						<!-- No room for it on a narrow phone; the pencil leads to it. -->
						<span class="max-[400px]:hidden"><SourceMark source={rule.reminder.source} /></span>
						{reminderText(rule.reminder, setup.templatesFor(part), setup.units)}
					</span>
				</span>
			</label>
			{#if rule.selected}
				<LastServiceButton bind:rule={() => rule, () => undefined} {title} {subject} class="px-2" />
				{#if part !== null}
					<Button
						id={changeReminderId(rule)}
						variant="ghost"
						size="icon"
						aria-label={`Change reminder: ${title}, ${subject}`}
						class="flex-none scroll-my-40"
						onclick={() => {
							reminding.open(part, rule);
						}}
					>
						<PencilSimpleIcon class="size-5" aria-hidden="true" />
					</Button>
				{/if}
			{/if}
			<label for={id} class="flex cursor-pointer items-center self-stretch pr-4 pl-1">
				<input
					{id}
					type="checkbox"
					aria-label={`${title} ${subject}`}
					bind:checked={
						() => rule.selected,
						(selected) => {
							setup.tick(rule, selected);
						}
					}
					class="size-5.5 flex-none accent-foreground"
				/>
			</label>
		</div>
	</li>
{/snippet}

{#each usual as part (part.path)}
	<section aria-labelledby={`${uid}-${part.path}`}>
		<div class="flex min-h-touch items-center justify-between gap-3 pr-1 pl-4">
			<h2 id={`${uid}-${part.path}`} class="text-small font-medium text-muted-foreground">
				{part.name}
			</h2>
			{#if setup.kindsFor(part).length > 0}
				<Button
					id={addReminderId(part)}
					variant="ghost"
					size="icon"
					aria-label={`Add reminder, ${part.name}`}
					class="flex-none scroll-my-40"
					onclick={() => {
						reminding.open(part, null);
					}}
				>
					<PlusIcon class="size-5" aria-hidden="true" />
				</Button>
			{/if}
		</div>
		<ul class="segments">
			{#each setup.rulesOf(part) as rule (rule.key)}
				{@render row(rule, part)}
			{/each}
		</ul>
	</section>
{/each}

{#if ofBike.length > 0}
	<section aria-labelledby={`${uid}-bike`}>
		<h2 id={`${uid}-bike`} class="px-4 pb-2 text-small font-medium text-muted-foreground">
			Whole bike
		</h2>
		<ul class="segments">
			{#each ofBike as rule (rule.key)}
				{@render row(rule, null)}
			{/each}
		</ul>
	</section>
{/if}

{#if others.length > 0}
	<section aria-labelledby={`${uid}-others`}>
		<h2 id={`${uid}-others`} class="px-4 pb-2 text-small font-medium text-muted-foreground">
			Add a reminder for
		</h2>
		<ul class="segments">
			{#each others as part (part.path)}
				<li class="grid grid-cols-1 overflow-hidden">
					<button
						id={addReminderId(part)}
						type="button"
						aria-label={`Add reminder, ${part.name}`}
						class="flex min-h-touch cursor-pointer scroll-my-40 items-center gap-3 px-4 py-2.5 text-left font-medium -outline-offset-2 hover:bg-raised"
						onclick={() => {
							reminding.open(part, null);
						}}
					>
						<PlusIcon size={20} weight="bold" aria-hidden="true" class="flex-none" />
						{part.name}
					</button>
				</li>
			{/each}
		</ul>
	</section>
{/if}

{#if usual.length + others.length + ofBike.length === 0}
	<p class="rounded-xl bg-card px-4 py-5 text-muted-foreground">No reminders for these parts.</p>
{/if}
