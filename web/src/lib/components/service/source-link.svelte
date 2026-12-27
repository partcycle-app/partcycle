<!-- Where a value comes from, on its site. -->
<script lang="ts">
	import { ArrowSquareOutIcon } from 'phosphor-svelte';
	import { cn } from '#lib/utils.js';

	let {
		url,
		filled = false
	}: {
		url: string;
		/** On an amber card. */
		filled?: boolean;
	} = $props();

	const site = $derived(new URL(url).hostname.replace(/^www\./, ''));
</script>

<!-- eslint-disable svelte/no-navigation-without-resolve -- another site -->
<a
	href={url}
	rel="external noopener noreferrer"
	target="_blank"
	class={cn(
		'flex min-h-touch items-center gap-1.5 rounded-lg px-3 text-small',
		filled
			? 'text-status-due-muted outline-status-due hover:bg-status-due/8'
			: 'text-muted-foreground hover:bg-raised/60'
	)}
>
	Source: {site}
	<ArrowSquareOutIcon size={16} aria-hidden="true" class="flex-none" />
</a>
<!-- eslint-enable svelte/no-navigation-without-resolve -->
