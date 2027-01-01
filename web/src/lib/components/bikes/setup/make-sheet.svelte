<!-- Brand and model of a part in the setup on a phone, one part after the other. -->
<script lang="ts">
	import type { BikeSetup } from '#lib/bikes/bike-setup.svelte.js';
	import type { SetupPart } from '#lib/bikes/setup.js';
	import { PartIcon } from '#lib/components/part-icon/index.js';
	import MakeFields from '#lib/components/parts/make-fields.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import Sheet from '#lib/components/ui/sheet.svelte';

	let {
		setup,
		part,
		next,
		onnext,
		onclose
	}: {
		setup: BikeSetup;
		part: SetupPart;
		/** The part after it, `null` for the last one. */
		next: SetupPart | null;
		onnext: () => void;
		onclose: () => void;
	} = $props();

	const other = $derived(setup.sameAs(part));
</script>

<Sheet
	title={part.name}
	subtitle="Brand and model"
	label={`Brand and model of ${part.name}`}
	{onclose}
>
	{#snippet icon()}<PartIcon type={part.type} class="size-7" />{/snippet}
	<!-- Room for the suggestions, which lie over what is below their field. -->
	<div class="flex min-h-96 flex-col gap-3">
		{#key part.path}
			<div class="segments">
				<MakeFields
					bind:make={
						() => part.make,
						(make) => {
							setup.setMake(part, make);
						}
					}
					catalog={setup.catalog}
					type={part.type}
					bikeType={setup.build?.bike_type ?? null}
				/>
			</div>
		{/key}
		{#if other !== null}
			<button
				type="button"
				onclick={() => {
					setup.setMake(part, other.make);
				}}
				class="flex min-h-row items-center gap-3.5 rounded-xl bg-card px-4 py-2 text-left hover:bg-raised"
			>
				<PartIcon type={part.type} />
				<span class="min-w-0 flex-1">
					<span class="block font-medium wrap-anywhere">{setup.makeOf(other)}</span>
					<span class="block text-small text-muted-foreground">
						Same as {other.name.toLowerCase()}
					</span>
				</span>
				<span class="font-semibold">Use</span>
			</button>
		{/if}
		<div class="mt-auto flex gap-2">
			<Button
				variant={next === null ? 'default' : 'tonal'}
				size="lg"
				class={next === null ? 'flex-1' : undefined}
				onclick={onclose}
			>
				Done
			</Button>
			{#if next !== null}
				<Button size="lg" class="min-w-0 flex-1" onclick={onnext}>
					<span class="truncate">Next: {next.name}</span>
				</Button>
			{/if}
		</div>
	</div>
</Sheet>
