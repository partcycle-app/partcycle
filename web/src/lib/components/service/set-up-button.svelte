<!-- Sets up suggested reminders for a part with one click. -->
<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { PlusIcon } from 'phosphor-svelte';
	import { showDone } from './done.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { UnitSystem } from '#lib/shared/format.js';
	import { Saving } from '#lib/shared/saving.svelte.js';
	import { setUpRules } from '#lib/service/suggested-rules.js';
	import { showToast } from '#lib/shared/toast.svelte.js';

	let {
		id,
		templates,
		label,
		units,
		class: className
	}: {
		/** The part. */
		id: string;
		templates: string[];
		/** What it does, for screen readers: "Set up reminder for Chain B". */
		label: string;
		units: UnitSystem;
		class?: string;
	} = $props();

	const saving = new Saving();

	async function setUp(): Promise<void> {
		await saving.run(async () => {
			const done = await setUpRules(
				templates.map((template) => ({ component_id: id, template })),
				units
			);
			if (typeof done === 'string') {
				// A toast says so: there is no room for it at the button.
				showToast(done);
				return done;
			}
			showDone(done);
			await refreshAll();
			return null;
		});
	}
</script>

<Button
	variant="ghost"
	aria-label={label}
	loading={saving.busy}
	class={className}
	onclick={() => void setUp()}
>
	<PlusIcon weight="bold" aria-hidden="true" />Set up
</Button>
