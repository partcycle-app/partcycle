<!--
  What to be reminded of for one part, on wide screens: closed the reminder,
  or the first one and how many more; open a small window with all services.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import { CaretDownIcon, WarningCircleIcon } from 'phosphor-svelte';
	import { Popover } from 'bits-ui';
	import type { components } from '#lib/api/schema.js';
	import type { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import SourceMark from '#lib/components/service/source-mark.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { SetupPart } from '#lib/bikes/setup.js';
	import { lastServiceProblem, type SetupService } from '#lib/bikes/setup-rules.js';
	import { cn } from '#lib/utils.js';
	import ServiceInterval from './service-interval.svelte';
	import ServiceList from './service-list.svelte';

	let {
		setup,
		part,
		subject
	}: {
		setup: BikeSetup;
		/** `null` for the bike itself. */
		part: SetupPart | null;
		/** Name of the part or the bike. */
		subject: string;
	} = $props();

	const uid = $props.id();
	const now = new Date();
	const services = $derived(setup.servicesOf(part));
	const rules = $derived(services.flatMap(({ rule }) => (rule?.selected === true ? [rule] : [])));
	const first = $derived(rules[0]);
	const text = $derived(
		rules.length === 0 ? 'None' : rules.map((rule) => setup.titleOf(rule)).join(', ')
	);
	const wrong = $derived(rules.some((rule) => lastServiceProblem(rule, now) !== null));

	let open = $state(false);
	/** The service whose interval the window shows instead of the list. */
	let service = $state.raw<SetupService | null>(null);

	const idOf = (kind: components['schemas']['ServiceKind']): string => `${uid}-${kind}`;

	async function toList(): Promise<void> {
		const kind = service?.kind;
		service = null;
		await tick();
		if (kind !== undefined) {
			// The keyboard goes on where it was.
			document.getElementById(idOf(kind))?.focus();
		}
	}
</script>

<div class="group relative w-full min-w-0">
	<Popover.Root
		bind:open
		onOpenChange={() => {
			service = null;
		}}
	>
		<Popover.Trigger>
			{#snippet child({ props })}
				<Button
					{...props}
					variant="ghost"
					aria-label={`Remind me, ${subject}: ${text}. Change`}
					class={cn(
						'w-full justify-start gap-2 pr-2.5 pl-3 font-normal desktop:h-8 desktop:min-h-0 desktop:pr-2.5 desktop:pl-3',
						'aria-expanded:bg-foreground aria-expanded:text-background',
						first === undefined && 'text-muted-foreground',
						wrong && !open && 'text-destructive'
					)}
				>
					{#if wrong}
						<WarningCircleIcon aria-hidden="true" class="size-4" />
					{/if}
					{#if first === undefined}
						None
					{:else}
						<span class="flex min-w-0 items-center [&_svg]:size-4">
							<SourceMark source={first.reminder.source} />
							<span class="truncate">{setup.titleOf(first)}</span>
						</span>
						{#if rules.length > 1}
							<span
								class={cn(
									'flex-none rounded-full px-2 text-small font-semibold',
									open ? 'bg-background/20' : 'bg-raised group-hover:bg-track'
								)}
							>
								+{rules.length - 1}
							</span>
						{/if}
					{/if}
					<CaretDownIcon
						aria-hidden="true"
						class={cn('ml-auto size-4 flex-none', open && 'rotate-180')}
					/>
				</Button>
			{/snippet}
		</Popover.Trigger>
		<Popover.Portal>
			<Popover.Content
				align="start"
				strategy="fixed"
				sideOffset={4}
				collisionPadding={12}
				aria-label={`Remind me, ${subject}`}
				onEscapeKeydown={(event: KeyboardEvent) => {
					if (service !== null) {
						event.preventDefault();
						void toList();
					}
				}}
				class="z-50 max-h-(--bits-popover-content-available-height) w-120 origin-(--bits-popover-content-transform-origin) scroll-area overflow-y-auto rounded-xl border bg-card p-2.5 text-card-foreground shadow-lg outline-none data-closed:animate-out data-closed:fade-out-0 data-closed:zoom-out-95 data-open:animate-in data-open:fade-in-0 data-open:zoom-in-95 desktop:text-small"
			>
				{#if service === null}
					<ServiceList
						{setup}
						{part}
						{services}
						{subject}
						{idOf}
						oninterval={(chosen: SetupService) => (service = chosen)}
						onclose={() => (open = false)}
					/>
				{:else}
					<ServiceInterval {setup} {part} {service} {subject} back={() => void toList()} />
				{/if}
			</Popover.Content>
		</Popover.Portal>
	</Popover.Root>
	{#if rules.length > 1 && !open}
		<!-- The button's name has them all, too. -->
		<ul
			aria-hidden="true"
			class="pointer-events-none absolute top-full left-0 z-40 mt-1 hidden rounded-md bg-raised px-3 py-2 shadow-lg group-hover:block"
		>
			{#each rules as rule (rule.key)}
				<li><SourceMark source={rule.reminder.source} /> {setup.titleOf(rule)}</li>
			{/each}
		</ul>
	{/if}
</div>
