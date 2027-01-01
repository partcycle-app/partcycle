<!--
  Intervals.icu as a row of a segmented list: how the connection is doing, or
  the way to connect. Where the server does not offer it: "Coming soon".
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { CaretRightIcon, PlugsIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import { ComingSoonRow } from '#lib/components/coming-soon/index.js';
	import { statusLine } from '#lib/imports/intervals.js';
	import { connectionOf, link } from '#lib/imports/sync.svelte.js';

	let {
		integration,
		title = 'Intervals.icu',
		note = 'New rides arrive on their own'
	}: {
		/** `null`: could not be loaded; its page says why. */
		integration: components['schemas']['Integration'] | null;
		title?: string;
		/** Shown while no account is linked. */
		note?: string;
	} = $props();

	const connection = $derived(connectionOf(integration));
</script>

{#if connection === null && integration?.methods.length === 0}
	<ComingSoonRow icon={PlugsIcon} {title} {note} />
{:else}
	<a
		href={resolve('/(app)/more/intervals')}
		aria-current={page.url.pathname === resolve('/(app)/more/intervals') ? 'page' : undefined}
		data-sveltekit-reset={page.url.pathname.startsWith(resolve('/(app)/more')) ? false : undefined}
		class="flex items-center gap-3.5 px-4 py-2 -outline-offset-2 hover:bg-raised aria-[current=page]:bg-selected"
	>
		<PlugsIcon size={24} aria-hidden="true" class="flex-none" />
		<span class="min-w-0 flex-1">
			<span class="block font-medium">{connection === null ? title : 'Intervals.icu'}</span>
			<span class="block text-small text-muted-foreground">
				{connection === null ? note : link.syncing ? 'Syncing' : statusLine(connection)}
			</span>
		</span>
		<CaretRightIcon size={18} weight="bold" aria-hidden="true" class="flex-none" />
	</a>
{/if}
