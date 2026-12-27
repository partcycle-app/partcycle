<!-- The menu of a bike: edit, retire, delete. -->
<script lang="ts">
	import { ArchiveIcon, PencilSimpleIcon, TrashIcon } from 'phosphor-svelte';
	import type { components } from '#lib/api/schema.js';
	import { ComingSoonMenu } from '#lib/components/coming-soon/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import type { BikeSheet } from './bike-sheet.js';

	let {
		bike,
		onopen
	}: { bike: components['schemas']['Bike']; onopen: (sheet: BikeSheet) => void } = $props();
</script>

<ComingSoonMenu label={bike.name}>
	<DropdownMenu.Item
		onSelect={() => {
			onopen('edit');
		}}
	>
		<PencilSimpleIcon aria-hidden="true" />Edit bike
	</DropdownMenu.Item>
	{#if (bike.retired_at ?? null) === null}
		<DropdownMenu.Item
			onSelect={() => {
				onopen('retire');
			}}
		>
			<ArchiveIcon aria-hidden="true" />Retire bike
		</DropdownMenu.Item>
	{/if}
	<DropdownMenu.Item
		onSelect={() => {
			onopen('delete');
		}}
	>
		<TrashIcon aria-hidden="true" />Delete bike
	</DropdownMenu.Item>
</ComingSoonMenu>
