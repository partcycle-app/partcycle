<!--
	Log service, with the due kind preselected. A second tab pushes a rule back
	once one is soon or due, whatever kind is chosen.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import type { components } from '#lib/api/schema.js';
	import Segmented from '#lib/components/ui/segmented.svelte';
	import type { ProductChoice } from '#lib/service/products.js';
	import {
		defaultKind,
		ruleToPushBack,
		sheetKinds,
		waxFormOf,
		type PushBackDraft,
		type ServiceDraft,
		type SheetKind
	} from '#lib/service/service.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import type { Logged } from '#lib/service/chain-condition.js';
	import LogServiceForm from './log-service-form.svelte';
	import PushBackForm from './push-back-form.svelte';

	type Component = components['schemas']['Component'];
	type ServiceRule = components['schemas']['ServiceRule'];
	type Wear = components['schemas']['Wear'];
	type ComponentTypeEntry = components['schemas']['ComponentTypeEntry'];

	let {
		subject,
		componentType,
		rules,
		stock,
		products,
		requested,
		pushBack: checkedFirst = false,
		units,
		ondone
	}: {
		subject: { id: string; type: string; wear: Wear[]; mounted: boolean };
		componentType: Pick<ComponentTypeEntry, 'service_kinds' | 'measurement' | 'measure_alone'>;
		rules: ServiceRule[];
		stock: Component[];
		/** Only for parts that are waxed or hold sealant. */
		products: ProductChoice | null;
		requested: string | null;
		/** Starts on the "Push back" tab. */
		pushBack?: boolean;
		units: UnitSystem;
		ondone: (done: Logged) => void;
	} = $props();

	const now = new Date();
	const kinds = $derived(sheetKinds(componentType));
	// The preselection is read once; the user changes it from there.
	// svelte-ignore state_referenced_locally
	let kind: SheetKind = $state(defaultKind(kinds, rules, requested));
	let mode = $state<'serviced' | 'checked'>(untrack(() => (checkedFirst ? 'checked' : 'serviced')));

	const pushed = $derived(ruleToPushBack(kinds, rules, kind));

	// Chain rotation: swap to the spare chain while logging the wax.
	const spare = $derived(subject.type === 'chain' && subject.mounted ? stock[0] : undefined);

	const last = untrack(() => products?.catalog.find((item) => item.id === products.last));
	const usualProduct = untrack(() =>
		products?.kind === 'wax' && waxFormOf(last) === null ? undefined : last?.id
	);

	// Kept here, so that nothing typed is lost on the way to the other tab and back.
	let note = $state('');
	let service = $state<ServiceDraft>({
		measured: '',
		when: null,
		product: usualProduct,
		swap: false
	});
	let pushBack = $state<PushBackDraft>({ picked: null, custom: '' });
</script>

<div class="flex flex-col gap-5">
	{#if pushed !== undefined}
		<Segmented
			label="What you did"
			options={[
				{ value: 'serviced', label: 'Log service' },
				{ value: 'checked', label: 'Push back' }
			]}
			bind:value={mode}
		/>
	{/if}

	{#if pushed !== undefined && mode === 'checked'}
		<PushBackForm rule={pushed} {units} {now} bind:note bind:draft={pushBack} {ondone} />
	{:else}
		<LogServiceForm
			{subject}
			{kinds}
			measurement={componentType.measurement}
			{rules}
			{spare}
			{products}
			{usualProduct}
			{units}
			{now}
			bind:kind
			bind:note
			bind:draft={service}
			{ondone}
		/>
	{/if}
</div>
