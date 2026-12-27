<!--
	What the manufacturer, we and the user say, one of them active. A tap
	switches at once; a source that has no value is said, unless the caller
	leaves it out.
-->
<script lang="ts">
	import { PencilSimpleIcon } from 'phosphor-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { Choice, IntervalSource } from '#lib/service/rule-card.js';
	import { sourceIcons } from '#lib/service/source-icons.js';
	import { cn } from '#lib/utils.js';

	let {
		choices,
		active,
		label: group,
		change,
		filled = false,
		onuse,
		onown
	}: {
		choices: Choice[];
		active: IntervalSource | null;
		/** Accessible name of the group. */
		label: string;
		/** Accessible name of the button to change the user's own. */
		change: string;
		/** On an amber card. */
		filled?: boolean;
		onuse: (source: IntervalSource) => void;
		/** Sets or changes the user's own. */
		onown: () => void;
	} = $props();

	const id = $props.id();
	const muted = $derived(filled ? 'text-status-due-muted' : 'text-muted-foreground');
	const strip = $derived(filled ? 'bg-status-due/12' : 'bg-raised');
</script>

{#snippet choice({ source, label, note, value, away = '' }: Choice)}
	{const Icon = $derived(sourceIcons[source])}
	{const chosen = $derived(source === active)}
	{#if value === null && source !== 'own'}
		<p class={cn('flex min-h-touch items-center gap-3 px-3 py-2', muted)}>
			<span class="w-5.5 flex-none"></span>
			<Icon size={20} aria-hidden="true" class="flex-none" />
			<span class="min-w-0 flex-1">
				<span class="block font-medium">{label}</span>
				<span class="block text-small">{note}</span>
			</span>
		</p>
	{:else if value === null}
		<button
			type="button"
			onclick={onown}
			class={cn(
				'flex min-h-touch w-full items-center gap-3 rounded-lg px-3 py-2 text-left',
				filled ? 'hover:bg-status-due/8' : 'hover:bg-raised/60'
			)}
		>
			<span class="w-5.5 flex-none"></span>
			<Icon size={20} aria-hidden="true" class="flex-none" />
			<span class="min-w-0 flex-1">
				<span class="block font-medium">{label}</span>
				<span class={cn('block text-small', muted)}>{note}</span>
			</span>
			<span class="font-semibold">Set</span>
		</button>
	{:else}
		<div class={cn('flex items-center rounded-lg', chosen && strip)}>
			<label
				class={cn(
					'flex min-h-touch min-w-0 flex-1 cursor-pointer items-center gap-3 rounded-lg px-3 py-2 -outline-offset-2 has-focus-visible:outline-2',
					filled ? 'outline-status-due' : 'outline-ring',
					!chosen && (filled ? 'hover:bg-status-due/8' : 'hover:bg-raised/60')
				)}
			>
				<input
					type="radio"
					name={`${id}-source`}
					value={source}
					checked={chosen}
					onchange={() => {
						onuse(source);
					}}
					class={cn(
						'size-5.5 flex-none appearance-none rounded-full border-2 outline-none checked:border-6',
						filled ? 'border-status-due' : 'border-muted-foreground checked:border-foreground'
					)}
				/>
				<Icon size={20} aria-hidden="true" class="flex-none" />
				<span class="min-w-0 flex-1">
					<span class="block font-medium">{label}</span>
					{#if note !== ''}
						<span class={cn('block text-small', muted)}>{note}</span>
					{/if}
				</span>
				<span class="flex-none text-right">
					<span class="block font-semibold">{value}</span>
					{#if away !== ''}
						<span class={cn('block text-small', muted)}>{away}</span>
					{/if}
				</span>
			</label>
			{#if source === 'own'}
				<Button
					variant="ghost"
					size="icon"
					aria-label={change}
					onclick={onown}
					class={cn('flex-none', filled && 'text-status-due hover:bg-status-due/12')}
				>
					<PencilSimpleIcon class="size-5" aria-hidden="true" />
				</Button>
			{/if}
		</div>
	{/if}
{/snippet}

<div role="radiogroup" aria-label={group} class="grid gap-segment">
	{#each choices as entry (entry.source)}
		{@render choice(entry)}
	{/each}
</div>
