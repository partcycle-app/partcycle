<script lang="ts">
	import { resolve } from '$app/paths';
	import { BellIcon } from 'phosphor-svelte';
	import PageHeader from '#lib/components/ui/page-header.svelte';
	import PartDetail from '#lib/components/parts/part-detail.svelte';
	import { widePart } from '#lib/components/parts/lazy.js';
	import { ComingSoonMenu } from '#lib/components/coming-soon/index.js';
	import { partNote } from '#lib/parts/part.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	widePart.follow();
	const WidePart = $derived(widePart.current);

	const part = $derived(data.part);
	const units = $derived(data.user.unit_system);
	const now = new Date();
	const back = $derived(
		data.bike === null
			? { href: resolve('/(app)/parts'), label: 'Parts' }
			: { href: resolve('/(app)/bikes/[id]', { id: data.bike.id }), label: data.bike.name }
	);
</script>

<svelte:head>
	<title>{part.name}</title>
</svelte:head>

{#if WidePart !== null}
	<!-- Each part starts without a form and with its whole history. -->
	{#key part.id}
		<WidePart view={data} {units} {back} />
	{/key}
{:else}
	<main class="mx-auto flex max-w-3xl flex-col gap-3 px-4 pt-7 pb-6 lg:pt-5">
		<PageHeader title={part.name} {back} note={partNote(part, data.bike, now)}>
			{#snippet actions()}
				<ComingSoonMenu label={part.name} items={[{ icon: BellIcon, label: 'Edit reminders' }]} />
			{/snippet}
		</PageHeader>
		<PartDetail view={data} {units} {now} />
	</main>
{/if}
