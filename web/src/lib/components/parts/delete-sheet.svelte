<!-- Delete a part that was entered by mistake. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import type { SubtreeRow } from '#lib/parts/rows.js';
	import type { Done } from '#lib/shared/undo.js';
	import { onPlainClick } from '#lib/utils.js';
	import DeleteForm from '#lib/components/ui/delete-form.svelte';
	import ToStock from './to-stock.svelte';

	let {
		subject,
		children,
		used,
		retired,
		ondone,
		onretire
	}: {
		subject: { id: string; name: string };
		children: SubtreeRow[];
		/** It has distance or history that would be lost. */
		used: boolean;
		retired: boolean;
		ondone: (done: Done) => void;
		/** "Retire instead"; without it that opens the sheet for it. */
		onretire?: (() => void) | undefined;
	} = $props();
</script>

<ToStock parts={children} />
<DeleteForm
	what="part"
	remove={() => api.DELETE('/v1/components/{id}', { params: { path: { id: subject.id } } })}
	ondone={() => {
		ondone({ message: `Deleted ${subject.name}`, gone: true });
	}}
	retire={used && !retired
		? {
				href: resolve('/(app)/parts/[id]/[action=action]', { id: subject.id, action: 'retire' }),
				onclick: onretire && onPlainClick(onretire)
			}
		: null}
>
	<li>Its services, measurements and reminders are deleted with it.</li>
	{#if children.length > 0}
		<li>The parts on it lose the distance they rode with it.</li>
	{/if}
</DeleteForm>
