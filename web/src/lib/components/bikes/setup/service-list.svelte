<!--
  The services a part can have, to tick, in the window of `remind-field`: the
  usual ones first. A ticked one has the day it was last done and a way to its
  interval.
-->
<script lang="ts">
	import { PencilSimpleIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import type { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import { ServiceIcon } from '#lib/components/service-icon/index.js';
	import SourceMark from '#lib/components/service/source-mark.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { ruleAction } from '#lib/service/status.js';
	import { either, reminderText } from '#lib/service/reminder.js';
	import type { SetupPart } from '#lib/bikes/setup.js';
	import type { SetupService } from '#lib/bikes/setup-rules.js';
	import LastServiceButton from './last-service-button.svelte';

	let {
		setup,
		part,
		services,
		subject,
		idOf,
		oninterval,
		onclose
	}: {
		/** The page's own state: ticking changes it. */
		setup: BikeSetup;
		/** `null` for the bike itself. */
		part: SetupPart | null;
		services: SetupService[];
		/** Name of the part or the bike. */
		subject: string;
		/** Id for the checkbox of a service. */
		idOf: (kind: components['schemas']['ServiceKind']) => string;
		/** Leads to the interval of a service. */
		oninterval: (service: SetupService) => void;
		onclose: () => void;
	} = $props();

	const uid = $props.id();
	const usual = $derived(services.filter((service) => service.usual));
	const more = $derived(services.filter((service) => !service.usual));
	const ticked = $derived(services.some(({ rule }) => rule?.selected === true));
	const exclusive = $derived(
		services.some(({ kind }) => services.some((other) => other.kind === either[kind]))
	);

	const columns = 'grid grid-cols-[minmax(0,1fr)_6.5rem_2.75rem] items-center';
	const heading = 'px-2.5 text-muted-foreground';
</script>

{#snippet row(service: SetupService)}
	{const { kind, rule } = $derived(service)}
	{const name = $derived(ruleAction(kind))}
	{const title = $derived(rule === null ? `${name}: set interval` : setup.titleOf(rule))}
	<li class={[columns, 'min-h-touch rounded-md hover:bg-raised']}>
		<label
			class="grid cursor-pointer grid-cols-[1.25rem_1.25rem_8rem_minmax(0,1fr)] items-center gap-2.5 self-stretch pl-2.5"
		>
			<input
				id={idOf(kind)}
				type="checkbox"
				aria-label={`${title} ${subject}`}
				checked={rule?.selected ?? false}
				onclick={(event: MouseEvent) => {
					if (rule === null) {
						// Ticked once it has an interval.
						event.preventDefault();
						oninterval(service);
					}
				}}
				onchange={(event: Event & { currentTarget: HTMLInputElement }) => {
					if (rule !== null) {
						setup.tick(rule, event.currentTarget.checked);
					}
				}}
				class="size-5 accent-foreground"
			/>
			<ServiceIcon {kind} class="size-5" />
			<span class="font-medium">{name}</span>
			<span class="text-muted-foreground">
				{#if rule === null}
					Set interval
				{:else}
					<SourceMark source={rule.reminder.source} />
					{reminderText(rule.reminder, setup.templatesFor(part), setup.units)}
				{/if}
			</span>
		</label>
		{#if rule?.selected}
			<LastServiceButton
				bind:rule={() => rule, () => undefined}
				{title}
				{subject}
				class="justify-start px-2 desktop:h-8 desktop:min-h-0 desktop:px-2"
			/>
			<Button
				variant="ghost"
				size="icon"
				aria-label={`Change interval: ${title}, ${subject}`}
				class="text-muted-foreground desktop:size-8 desktop:min-h-0"
				onclick={() => {
					oninterval(service);
				}}
			>
				<PencilSimpleIcon class="size-4" aria-hidden="true" />
			</Button>
		{/if}
	</li>
{/snippet}

<div class={[columns, 'min-h-6']}>
	<p id={`${uid}-first`} class={heading}>{usual.length > 0 ? 'Usual' : 'Services'}</p>
	{#if ticked}
		<p aria-hidden="true" class="px-2 text-muted-foreground">Last service</p>
	{/if}
</div>
<ul aria-labelledby={`${uid}-first`}>
	{#each usual.length > 0 ? usual : more as service (service.kind)}
		{@render row(service)}
	{/each}
</ul>
{#if usual.length > 0 && more.length > 0}
	<p id={`${uid}-more`} class={[heading, 'pt-2']}>More</p>
	<ul aria-labelledby={`${uid}-more`}>
		{#each more as service (service.kind)}
			{@render row(service)}
		{/each}
	</ul>
{/if}
<div class="flex items-center gap-3 pt-2 pl-2.5">
	{#if exclusive}
		<p class="text-muted-foreground">Wax or lube, not both.</p>
	{/if}
	<Button variant="tonal" class="ml-auto min-w-24" onclick={onclose}>Done</Button>
</div>
