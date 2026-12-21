<script lang="ts">
	import { resolve } from '$app/paths';
	import { CaretLeftIcon } from 'phosphor-svelte';
	import PartDetail from '#lib/components/bike/part-detail.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const part = $derived(data.part);
	const units = $derived(data.user.unit_system);
	const now = new Date();
</script>

<svelte:head>
	<title>{part.name}</title>
</svelte:head>

<main class="mx-auto flex max-w-3xl flex-col gap-4 px-5 pt-11 pb-6">
	{#if data.bike !== null}
		<a
			href={resolve('/(app)/bikes/[id]', { id: data.bike.id })}
			class="-ml-1 flex min-h-8 items-center gap-0.5 self-start text-link hover:underline"
		>
			<CaretLeftIcon size={18} aria-hidden="true" />{data.bike.name}
		</a>
	{:else}
		<a
			href={resolve('/(app)/parts')}
			class="-ml-1 flex min-h-8 items-center gap-0.5 self-start text-link hover:underline"
		>
			<CaretLeftIcon size={18} aria-hidden="true" />Parts
		</a>
	{/if}

	<PartDetail view={data} {units} {now} />
</main>
