<!-- What can be done with a part: service, swap, mount and the like. -->
<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import {
		ArchiveIcon,
		ArrowCounterClockwiseIcon,
		ArrowsLeftRightIcon,
		MinusCircleIcon,
		PlusCircleIcon,
		WrenchIcon
	} from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import { showDone } from '#lib/components/service/done.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import type { PartView } from '#lib/parts/part-page.js';
	import { statusOf } from '#lib/service/status.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import { cn } from '#lib/utils.js';
	import { actionLinks, type OnAction } from './action-link.js';

	let {
		view,
		dense = false,
		onaction
	}: {
		view: PartView;
		/** In a pane. */
		dense?: boolean;
		onaction?: OnAction;
	} = $props();

	const part = $derived(view.part);
	const mount = $derived(part.mount ?? null);
	const retired = $derived((part.retired_at ?? null) !== null);
	const serviceable = $derived(part.serviceable && !retired);
	const due = $derived(view.rules.some((rule) => statusOf(rule) === 'due'));
	const link = $derived(actionLinks(part.id, onaction));

	const restoring = new Saving();

	/** Takes a retired part back into stock. */
	async function restore(): Promise<void> {
		const { id, name, retired_at: before } = part;
		const retireAt = (at: string | null) =>
			api.PATCH('/v1/components/{id}', { params: { path: { id } }, body: { retired_at: at } });
		await restoring.run(async () => {
			const answer = await ask(retireAt(null));
			if (!answer.ok) {
				return answer.message;
			}
			showDone({ message: `${name} is in stock`, undo: () => retireAt(before ?? null) });
			await refreshAll();
			return null;
		});
	}

	// Equal widths, unless a label needs more on a small phone.
	const actionButton = 'min-w-fit flex-1 gap-1.5 px-1 min-[22.5rem]:px-2 desktop:px-2';
</script>

{#if mount === null && !retired}
	<!-- One amber thing at a time: a due service comes first. -->
	<Button {...link('mount')} size={dense ? 'default' : 'lg'} variant={due ? 'tonal' : 'default'}>
		<PlusCircleIcon aria-hidden="true" />Mount on a bike
	</Button>
{/if}

{#if serviceable || !retired}
	<!-- The panel is too narrow for icons next to the labels. -->
	<div class={cn('flex gap-2', dense && '[&_svg]:hidden')}>
		{#if serviceable}
			<Button {...link('service')} variant="tonal" class={actionButton}>
				<WrenchIcon aria-hidden="true" />Service
			</Button>
		{/if}
		{#if mount !== null}
			<Button {...link('swap')} variant="tonal" class={actionButton}>
				<ArrowsLeftRightIcon aria-hidden="true" />Swap
			</Button>
			<Button {...link('unmount')} variant="tonal" class={actionButton}>
				<MinusCircleIcon aria-hidden="true" />Unmount
			</Button>
		{:else}
			<Button {...link('retire')} variant="tonal" class={actionButton}>
				<ArchiveIcon aria-hidden="true" />Retire
			</Button>
		{/if}
	</div>
{/if}

{#if retired}
	<Button variant="tonal" loading={restoring.busy} onclick={() => void restore()}>
		<ArrowCounterClockwiseIcon aria-hidden="true" />Back in stock
	</Button>
	{#if restoring.failure !== null}
		<FormError message={restoring.failure} />
	{/if}
{/if}
