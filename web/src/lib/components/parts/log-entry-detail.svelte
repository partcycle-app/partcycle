<!-- An entry of the bike's log in the pane: what happened, when, to which part, and the note. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { CaretRightIcon } from 'phosphor-svelte';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { beforeText } from '#lib/service/chain-condition.js';
	import { logWhen, type LogLine } from '#lib/parts/log.js';

	let { line }: { line: LogLine } = $props();

	const productLabel = $derived(
		line.service?.kind === 'wax'
			? 'Wax'
			: line.service?.kind === 'sealant_refresh'
				? 'Sealant'
				: 'Product'
	);

	const before = $derived(
		line.service === null ? null : beforeText(line.service.condition, line.service.wet)
	);

	const row = 'flex items-center gap-3.5 px-4 py-2.5 desktop:min-h-row-dense';
</script>

{#snippet part()}
	<PartIcon type={line.part.type} class="flex-none" />
	<span class="min-w-0 flex-1">
		<span class="block truncate font-medium">{line.part.name}</span>
		<span class="block truncate text-small text-muted-foreground">
			{[line.type, line.elsewhere === null ? '' : `then ${line.elsewhere}`]
				.filter(Boolean)
				.join(', ')}
		</span>
	</span>
{/snippet}

<header class="pr-12">
	<h2 id="detail-title" class="text-title leading-tight font-semibold wrap-anywhere">
		{line.text}
	</h2>
	<p class="text-small text-muted-foreground">
		<time datetime={line.at.toISOString()}>{logWhen(line.at, new Date())}</time>
	</p>
</header>

<div class="segments">
	{#if line.part.isBike}
		<div class={row}>{@render part()}</div>
	{:else}
		<a
			href={resolve('/(app)/parts/[id]', { id: line.part.id })}
			class={[row, '-outline-offset-2 hover:bg-raised']}
		>
			{@render part()}
			<CaretRightIcon size={16} weight="bold" aria-hidden="true" />
		</a>
	{/if}
	{#if line.service !== null && line.service.product !== null}
		<div class="px-4 py-2.5 desktop:min-h-row-dense">
			<p class="text-small text-muted-foreground">{productLabel}</p>
			<p class="wrap-anywhere">{line.service.product}</p>
		</div>
	{/if}
	{#if before !== null}
		<div class="px-4 py-2.5 desktop:min-h-row-dense">
			<p class="text-small text-muted-foreground">Chain before</p>
			<p class="first-letter:uppercase">{before}</p>
		</div>
	{/if}
	{#if line.note !== null}
		<div class="px-4 py-2.5 desktop:min-h-row-dense">
			<p class="text-small text-muted-foreground">Note</p>
			<p class="wrap-anywhere whitespace-pre-line">{line.note}</p>
		</div>
	{/if}
</div>
