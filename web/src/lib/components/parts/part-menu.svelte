<!-- The menu of a part on its own page on phones: edit, delete. -->
<script lang="ts">
	import { PencilSimpleIcon, TrashIcon } from 'phosphor-svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import type { components } from '#lib/api/schema.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import MoreMenu from '#lib/components/ui/more-menu.svelte';

	let { part }: { part: Pick<components['schemas']['Component'], 'id' | 'name'> } = $props();

	function open(action: 'edit' | 'delete'): void {
		void goto(resolve('/(app)/parts/[id]/[action=action]', { id: part.id, action }));
	}
</script>

<MoreMenu label={part.name}>
	<DropdownMenu.Item
		onSelect={() => {
			open('edit');
		}}
	>
		<PencilSimpleIcon aria-hidden="true" />Edit part
	</DropdownMenu.Item>
	<DropdownMenu.Item
		onSelect={() => {
			open('delete');
		}}
	>
		<TrashIcon aria-hidden="true" />Delete part
	</DropdownMenu.Item>
</MoreMenu>
