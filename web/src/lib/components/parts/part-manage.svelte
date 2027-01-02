<!-- Edit and delete a part, in the pane. Its own page has them at the top. -->
<script lang="ts">
	import { PencilSimpleIcon, TrashIcon } from 'phosphor-svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { actionLinks, type OnAction } from './action-link.js';

	let {
		id,
		class: className,
		onaction
	}: { id: string; class: string; onaction?: OnAction } = $props();

	const link = $derived(actionLinks(id, onaction));
</script>

<div class={['grid gap-2', className]}>
	<Button {...link('edit')} variant="tonal">
		<PencilSimpleIcon aria-hidden="true" />Edit part
	</Button>
	<Button {...link('delete')} variant="tonal">
		<TrashIcon aria-hidden="true" />Delete part
	</Button>
</div>
