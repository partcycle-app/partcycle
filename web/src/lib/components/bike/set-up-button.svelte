<!-- Sets up suggested reminders for a part with one click. -->
<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { PlusIcon } from 'phosphor-svelte';
	import { offline } from '#lib/api/client.js';
	import { showDone } from '#lib/components/sheet/done.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import type { UnitSystem } from '#lib/format.js';
	import { setUpRules } from '#lib/suggested-rules.js';
	import { showToast } from '#lib/toast.svelte.js';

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

	let saving = $state(false);

	async function setUp(): Promise<void> {
		saving = true;
		try {
			const done = await setUpRules(
				templates.map((template) => ({ component_id: id, template })),
				units
			);
			if (typeof done === 'string') {
				showToast(done);
			} else {
				showDone(done);
			}
			await refreshAll();
		} catch {
			showToast(offline.detail ?? offline.title);
		} finally {
			saving = false;
		}
	}
</script>

<Button
	variant="ghost"
	aria-label={label}
	loading={saving}
	class={className}
	onclick={() => void setUp()}
>
	<PlusIcon weight="bold" aria-hidden="true" />Set up
</Button>
