<!-- "Sync" in a title row; only there while an account is linked and set up. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ArrowsClockwiseIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { isRevoked } from '#lib/imports/intervals.js';
	import { connectionOf, link, syncNow } from '#lib/imports/sync.svelte.js';

	let {
		integration,
		icon = false
	}: {
		integration: components['schemas']['Integration'] | null;
		/** The icon alone, for phones. */
		icon?: boolean;
	} = $props();

	const connection = $derived(connectionOf(integration));

	async function sync(): Promise<void> {
		if (connection === null) {
			return;
		}
		// Only linking again helps; its page explains that.
		await (isRevoked(connection) ? goto(resolve('/(app)/more/intervals')) : syncNow(connection));
	}
</script>

{#if connection?.status === 'active'}
	<Button
		variant={icon ? 'ghost' : 'tonal'}
		size={icon ? 'icon' : 'default'}
		aria-label="Sync rides"
		title="Sync rides from Intervals.icu"
		loading={link.syncing}
		onclick={() => void sync()}
	>
		<ArrowsClockwiseIcon aria-hidden="true" class={icon ? 'size-6 desktop:size-5' : undefined} />
		{#if !icon}Sync{/if}
	</Button>
{/if}
