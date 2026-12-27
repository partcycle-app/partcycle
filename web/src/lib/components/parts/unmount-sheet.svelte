<!--
	Unmount: the part comes off with everything on it (a wheel keeps its tire
	and cassette) and goes to stock, or is retired (then the parts on it go to
	stock). The slot stays empty.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { MinusCircleIcon, WarningIcon } from 'phosphor-svelte';
	import { ask } from '#lib/api/ask.js';
	import { api } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/ui/form-error.svelte';
	import { partLabel } from '#lib/parts/labels.js';
	import type { SubtreeRow } from '#lib/parts/rows.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import type { Done } from '#lib/shared/undo.js';
	import { onPlainClick } from '#lib/utils.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import Segmented from '#lib/components/ui/segmented.svelte';
	import WhenField from '#lib/components/day/when-field.svelte';

	type ComponentType = components['schemas']['ComponentType'];
	type CurrentMount = components['schemas']['CurrentMount'];

	let {
		subject,
		bikeName,
		children,
		ondone,
		onswap
	}: {
		subject: {
			id: string;
			name: string;
			type: ComponentType;
			mount: CurrentMount | null;
		};
		bikeName: string | null;
		children: SubtreeRow[];
		ondone: (done: Done) => void;
		onswap?: () => void;
	} = $props();

	const name = $derived(partLabel(subject.type, null).toLowerCase());

	let goesTo: 'stock' | 'retired' = $state('stock');
	let when: string | null = $state(null);
	const saving = new Saving();

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		await saving.submit(async () => {
			const params = { path: { id: subject.id } };
			const at = (when === null ? new Date() : new Date(when)).toISOString();
			const retire = goesTo === 'retired';
			const answer = await (retire
				? // Retiring closes the open mounts of the part and of everything on it.
					ask(api.PATCH('/v1/components/{id}', { params, body: { retired_at: at } }))
				: ask(api.POST('/v1/components/{id}/unmount', { params, body: { at } })));
			if (!answer.ok) {
				return answer.message;
			}
			ondone({ message: `${subject.name} ${retire ? 'retired' : 'is in stock'}` });
			return null;
		});
	}
</script>

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	{#if subject.mount === null}
		<p class="px-4 text-muted-foreground">{subject.name} is already in stock.</p>
	{:else}
		{#if children.length > 0}
			<section aria-labelledby="along" class="flex flex-col gap-2">
				<h3 id="along" class="px-4 text-small font-medium text-muted-foreground">
					{goesTo === 'retired' ? 'These parts go to stock' : 'These parts come along'}
				</h3>
				<ul class="segments">
					{#each children as row (row.id)}
						<li class="flex min-h-row-dense! items-center gap-3.5 px-4 py-2">
							<PartIcon type={row.type} />
							<span class="min-w-0 flex-1 font-medium wrap-anywhere">{row.name}</span>
							<span class="text-small text-muted-foreground">{row.label}</span>
						</li>
					{/each}
				</ul>
			</section>
		{/if}

		<div class="flex flex-col gap-2">
			<p class="px-4 text-small font-medium text-muted-foreground">The {name} goes to</p>
			<Segmented
				label={`The ${name} goes to`}
				options={[
					{ value: 'stock', label: 'Stock' },
					{ value: 'retired', label: 'Retired' }
				]}
				bind:value={goesTo}
			/>
		</div>

		<div class="segments"><WhenField bind:value={when} /></div>

		<p class="flex items-start gap-2.5 px-2 text-small">
			<WarningIcon size={20} aria-hidden="true" class="flex-none" />
			<span>
				{#if goesTo === 'stock'}
					Rides{bikeName === null ? '' : ` on ${bikeName}`} don’t count for {children.length > 0
						? 'these parts'
						: 'it'} until you mount {children.length > 0 ? 'them' : 'it'} again.
				{:else}
					A retired part keeps its distance and history but leaves your stock.
				{/if}
			</span>
		</p>

		{#if saving.failure !== null}
			<FormError message={saving.failure} />
		{/if}

		<div class="flex flex-col gap-1">
			<Button type="submit" size="lg" loading={saving.busy}>
				<MinusCircleIcon aria-hidden="true" />Unmount
			</Button>
			<Button
				variant="ghost"
				size="lg"
				class="text-body font-semibold"
				href={resolve('/(app)/parts/[id]/[action=action]', { id: subject.id, action: 'swap' })}
				data-sveltekit-replacestate
				onclick={onswap && onPlainClick(onswap)}
			>
				Swap instead
			</Button>
		</div>
	{/if}
</form>
