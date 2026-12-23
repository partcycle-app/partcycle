<!--
	Unmount: the part comes off with everything on it (a wheel keeps its tire
	and cassette) and goes to stock, or is retired (then the parts on it go to
	stock). The slot stays empty.
-->
<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		ArchiveIcon,
		ArrowsLeftRightIcon,
		MinusCircleIcon,
		PackageIcon,
		WarningIcon
	} from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import FormError from '#lib/components/app/form-error.svelte';
	import { partLabel, type SubtreeRow } from '#lib/bike.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import { formatDistance, formatMonthYear, type UnitSystem } from '#lib/format.js';
	import type { Done } from '#lib/service.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import Segmented from './segmented.svelte';
	import WhenField from './when-field.svelte';

	type ComponentType = components['schemas']['ComponentType'];
	type CurrentMount = components['schemas']['CurrentMount'];

	let {
		subject,
		bikeName,
		children,
		units,
		ondone
	}: {
		subject: {
			id: string;
			name: string;
			type: ComponentType;
			usage: { distance: number };
			mount: CurrentMount | null;
		};
		bikeName: string | null;
		children: SubtreeRow[];
		units: UnitSystem;
		ondone: (done: Done) => void;
	} = $props();

	const where = $derived.by(() => {
		const km = formatDistance(subject.usage.distance, units);
		if (subject.mount === null) {
			return `In stock, ${km} ridden`;
		}
		const since = formatMonthYear(new Date(subject.mount.mounted_at));
		return `${bikeName === null ? 'Mounted' : `On ${bikeName}`} since ${since}, ${km} ridden`;
	});
	const slot = $derived(partLabel(subject.type, subject.mount?.slot ?? null).toLowerCase());

	let goesTo: 'stock' | 'retired' = $state('stock');
	let when: string | null = $state(null);
	let saving = $state(false);
	let failure: string | null = $state(null);

	async function save(event: SubmitEvent): Promise<void> {
		event.preventDefault();
		failure = null;
		saving = true;
		const at = (when === null ? new Date() : new Date(when)).toISOString();
		try {
			const result =
				goesTo === 'retired'
					? // Retiring closes the open mounts of the part and of everything on it.
						await api.PATCH('/v1/components/{id}', {
							params: { path: { id: subject.id } },
							body: { retired_at: at }
						})
					: await api.POST('/v1/components/{id}/unmount', {
							params: { path: { id: subject.id } },
							body: { at }
						});
			if (result.data === undefined) {
				const problem = problemOf(result);
				failure = problem.detail ?? problem.title;
				saving = false;
				return;
			}
			// Stays locked while the sheet closes and the page behind it loads.
			ondone({
				message: goesTo === 'retired' ? `${subject.name} retired` : `${subject.name} is in stock`
			});
		} catch {
			failure = offline.detail ?? offline.title;
			saving = false;
		}
	}
</script>

<form onsubmit={save} class="flex flex-col gap-5" novalidate>
	<p class="px-2 text-small text-muted-foreground">{where}</p>

	{#if subject.mount === null}
		<p class="text-muted-foreground">{subject.name} is already in stock.</p>
	{:else}
		{#if children.length > 0}
			<section aria-labelledby="along" class="flex flex-col gap-1.5">
				<h3 id="along" class="px-2 text-small font-medium text-muted-foreground">
					{children.length}
					{children.length === 1 ? 'part' : 'parts'}
					{goesTo === 'retired' ? 'to stock' : 'on it'}
				</h3>
				<ul class="segments">
					{#each children as row (row.id)}
						<li class="flex min-h-row-dense items-center gap-3.5 px-4">
							<PartIcon type={row.type} />
							<span class="flex-1 font-medium">{row.name}</span>
							<span class="text-small text-muted-foreground">{row.label}</span>
						</li>
					{/each}
				</ul>
			</section>
		{/if}

		<div class="flex flex-col gap-1.5">
			<p class="font-semibold">Goes to</p>
			<Segmented
				label={`${subject.name} goes to`}
				options={[
					{ value: 'stock', label: 'Stock', icon: PackageIcon },
					{ value: 'retired', label: 'Retired', icon: ArchiveIcon }
				]}
				bind:value={goesTo}
			/>
		</div>

		<p class="flex items-start gap-2 text-small text-muted-foreground">
			<WarningIcon size={16} aria-hidden="true" class="mt-0.5 flex-none" />
			<span>
				The {slot} slot{bikeName === null ? '' : ` on ${bikeName}`} stays empty.
				{#if goesTo === 'stock'}
					Rides don’t count for {children.length > 0 ? 'these parts' : 'it'} until {children.length >
					0
						? 'they’re'
						: 'it’s'} mounted again.
				{:else}
					A retired part keeps its km and history but leaves your stock.
				{/if}
			</span>
		</p>

		<WhenField bind:value={when} />

		{#if failure !== null}
			<FormError message={failure} />
		{/if}

		<div class="grid grid-cols-2 gap-2">
			<Button
				variant="tonal"
				size="lg"
				class="px-4 text-body"
				href={resolve('/(app)/parts/[id]/[action=action]', { id: subject.id, action: 'swap' })}
				data-sveltekit-replacestate
			>
				<ArrowsLeftRightIcon aria-hidden="true" />Swap instead
			</Button>
			<Button type="submit" size="lg" loading={saving}>
				<MinusCircleIcon aria-hidden="true" />Unmount
			</Button>
		</div>
	{/if}
</form>
