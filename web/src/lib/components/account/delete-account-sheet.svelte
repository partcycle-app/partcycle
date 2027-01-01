<!-- Delete the account, after typing its address: there is no way back. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import DeleteForm from '#lib/components/ui/delete-form.svelte';
	import Sheet from '#lib/components/ui/sheet.svelte';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Label } from '#lib/components/ui/label/index.js';
	import ExportRow from './export-row.svelte';

	let { email, onclose }: { email: string; onclose: () => void } = $props();

	let typed = $state('');

	function check(): string | null {
		return typed.trim().toLowerCase() === email.toLowerCase()
			? null
			: 'Type the address of your account to delete it.';
	}

	function leave(): void {
		void goto(resolve('/sign-in'), { replace: true, state: { accountDeleted: true } });
	}
</script>

<Sheet submits="Delete" title="Delete account" subtitle={email} label="Delete account" {onclose}>
	<div class="segments"><ExportRow /></div>
	<DeleteForm what="account" remove={() => api.DELETE('/v1/users/me')} ondone={leave} {check}>
		<li>Your bikes, parts, rides and service log are deleted.</li>
		<li>Linked accounts such as Intervals.icu are disconnected.</li>
		<li>Backups may hold a copy for some weeks until they expire.</li>
		{#snippet confirm()}
			<div class="flex flex-col gap-3">
				<Label for="delete-email">Type your email address to confirm</Label>
				<Input
					id="delete-email"
					type="email"
					inputmode="email"
					autocomplete="off"
					autocapitalize="none"
					spellcheck={false}
					placeholder={email}
					bind:value={typed}
				/>
			</div>
		{/snippet}
	</DeleteForm>
</Sheet>
