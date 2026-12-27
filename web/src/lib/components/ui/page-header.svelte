<!-- Title row of a page: way back, title, actions on the right. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { CaretLeftIcon } from 'phosphor-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { backOnClick } from '#lib/shared/way-back.js';
	import { cn } from '#lib/utils.js';

	let {
		title,
		back,
		note = '',
		actions
	}: {
		title: string;
		/**
		 * With `href` to the page before this one, or to `href` if it was opened
		 * directly; `leaving` as in `goBack`. `phone`: only where there is no side
		 * menu to go back with.
		 */
		back?: { phone?: boolean } & (
			{ href: string; leaving?: string } | { label: string; onclick: () => void }
		);
		/** One line below the title. */
		note?: string;
		actions?: Snippet;
	} = $props();
</script>

<header>
	<div class="flex min-h-16 items-center gap-1 lg:min-h-12">
		{#if back !== undefined}
			<Button
				href={'href' in back ? back.href : undefined}
				onclick={'onclick' in back ? back.onclick : backOnClick(back.href, back.leaving)}
				variant="ghost"
				size="icon"
				aria-label={'label' in back ? `Back to ${back.label}` : 'Back'}
				class={cn('-ml-3 desktop:-ml-2', back.phone === true && 'lg:hidden')}
			>
				<CaretLeftIcon aria-hidden="true" class="size-6 desktop:size-5" />
			</Button>
		{/if}
		<h1
			class="line-clamp-2 min-w-0 flex-1 text-heading leading-tight font-semibold tracking-tight wrap-anywhere"
		>
			{title}
		</h1>
		{@render actions?.()}
	</div>
	{#if note !== ''}
		<p class="text-muted-foreground lg:text-small">{note}</p>
	{/if}
</header>
