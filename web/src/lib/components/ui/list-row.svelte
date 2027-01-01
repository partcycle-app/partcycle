<!--
	A row of a list (`segments`): an icon, the title with a day or value on the
	right, and the details below it over the whole width. As a link, a button or
	plain. For the history of a part, the log, rides and the like.
-->
<script lang="ts">
	import { PencilSimpleIcon } from 'phosphor-svelte';
	import type { Snippet } from 'svelte';
	import { cn } from '#lib/utils.js';

	let {
		title,
		aside,
		at,
		details = [],
		current = false,
		href,
		onedit,
		icon,
		below
	}: {
		title: string;
		/** On the right of the title: the day, a number. */
		aside?: string;
		/** The moment `aside` stands for, if it is one. */
		at?: Date;
		/** A line each, below the title. */
		details?: string[];
		/** Marked, as it is what the page is about. */
		current?: boolean;
		/** Where the row leads; callers build it with resolve(). */
		href?: string;
		/** Opens the form to correct it; the row gets a pencil. */
		onedit?: () => void;
		/** 20 px on desktop, 24 on phones: `size-6 desktop:size-5`. */
		icon?: Snippet;
		/** Below the details, for more than text. */
		below?: Snippet;
	} = $props();

	const row = 'flex min-w-0 flex-1 gap-3.5 px-4 py-3 desktop:gap-3';
	const active =
		'group cursor-pointer text-left -outline-offset-2 hover:bg-raised focus-visible:bg-raised';
</script>

{#snippet content()}
	{#if icon !== undefined}
		<span class="flex h-lh flex-none items-center">{@render icon()}</span>
	{/if}
	<span class="min-w-0 flex-1">
		<span class="flex items-baseline justify-between gap-2">
			<span class="line-clamp-3 min-w-0 font-medium wrap-anywhere">{title}</span>
			<span class="relative flex flex-none items-baseline gap-2 text-small text-muted-foreground">
				{#if onedit !== undefined}
					<!-- Under the mouse it lies over the end of a long title, so nothing moves. -->
					<span
						class="self-center desktop:absolute desktop:inset-y-0 desktop:right-full desktop:flex desktop:items-center desktop:bg-raised desktop:px-2 desktop:text-foreground desktop:opacity-0 desktop:group-hover:opacity-100 desktop:group-focus-visible:opacity-100"
					>
						<PencilSimpleIcon size={16} aria-label="Edit" />
					</span>
				{/if}
				{#if at !== undefined}
					<time datetime={at.toISOString()}>{aside}</time>
				{:else if aside !== undefined}
					<span>{aside}</span>
				{/if}
			</span>
		</span>
		{#each details as detail (detail)}
			<span class="mt-0.5 block text-small wrap-anywhere text-muted-foreground">{detail}</span>
		{/each}
		{@render below?.()}
	</span>
{/snippet}

<li
	aria-current={current ? 'true' : undefined}
	class={cn('flex min-h-0! overflow-hidden', current && 'bg-selected!')}
>
	{#if href !== undefined}
		<a {href} class={[row, active]}>{@render content()}</a>
	{:else if onedit !== undefined}
		<button type="button" class={[row, active]} onclick={onedit}>{@render content()}</button>
	{:else}
		<div class={row}>{@render content()}</div>
	{/if}
</li>
