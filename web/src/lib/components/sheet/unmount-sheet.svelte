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
		StackIcon,
		WarningIcon
	} from 'phosphor-svelte';
	import { api, offline, problemOf } from '#lib/api/client.js';
	import type { components } from '#lib/api/schema.js';
	import { partLabel, type SubtreeRow } from '#lib/bike.js';
	import { formatDistance, formatMonthYear, type UnitSystem } from '#lib/format.js';
	import type { Done } from '#lib/service.js';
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
			return `In stock · ${km}`;
		}
		const since = formatMonthYear(new Date(subject.mount.mounted_at));
		return `${bikeName === null ? 'Mounted' : `On ${bikeName}`} since ${since} · ${km}`;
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
				return;
			}
			ondone({
				message: goesTo === 'retired' ? `${subject.name} retired` : `${subject.name} is in stock`
			});
		} catch {
			failure = offline.detail ?? offline.title;
		} finally {
			saving = false;
		}
	}
</script>

<form onsubmit={save} class="flex flex-col gap-4.5" novalidate>
	<div class="flex items-center gap-2.5">
		<span
			aria-hidden="true"
			class="flex size-9 flex-none items-center justify-center rounded-full border-[1.5px] border-border-strong text-muted-foreground"
		>
			<StackIcon size={18} />
		</span>
		<p class="min-w-0 flex-1">
			<span class="block font-semibold">{subject.name}</span>
			<span class="text-small text-muted-foreground">{where}</span>
		</p>
	</div>

	{#if subject.mount === null}
		<p class="text-muted-foreground">{subject.name} is already in stock.</p>
	{:else}
		{#if children.length > 0}
			<section aria-labelledby="along" class="flex flex-col gap-1.5">
				<h3
					id="along"
					class="font-mono text-label font-medium tracking-[0.08em] text-muted-foreground uppercase"
				>
					{goesTo === 'retired' ? 'Go to stock' : 'Comes along'} · {children.length}
					{children.length === 1 ? 'part' : 'parts'}
				</h3>
				<ul class="rounded-lg border bg-card px-3 py-1">
					{#each children as row (row.id)}
						<li class="flex min-h-9 items-center gap-3 border-b text-small last:border-b-0">
							<span class="flex-1 font-semibold">{row.name}</span>
							<span class="text-muted-foreground">{row.label}</span>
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
			<p role="alert" class="flex items-start gap-2 text-small text-destructive">
				<WarningIcon size={16} weight="bold" aria-hidden="true" class="mt-0.5 flex-none" />{failure}
			</p>
		{/if}

		<div class="grid grid-cols-2 gap-2">
			<a
				href={resolve('/(app)/parts/[id]/[action=action]', { id: subject.id, action: 'swap' })}
				data-sveltekit-replacestate
				class="inline-flex min-h-13 items-center justify-center gap-2 rounded-lg border font-semibold hover:bg-accent"
			>
				<ArrowsLeftRightIcon size={20} aria-hidden="true" />Swap instead
			</a>
			<button
				type="submit"
				disabled={saving}
				class="inline-flex min-h-13 items-center justify-center gap-2 rounded-lg bg-primary text-lead font-semibold text-primary-foreground hover:bg-primary/80 disabled:opacity-50"
			>
				<MinusCircleIcon size={20} aria-hidden="true" />Unmount
			</button>
		</div>
	{/if}
</form>
