<!--
  Frame around both steps of signing in: what the app is for with a bike whose
  chain is due, and the step itself. Wide screens show both side by side,
  phones the bike only on the first step.
-->
<script lang="ts">
	import { page } from '$app/state';
	import BikeDrawing from '#lib/components/parts/drawing/bike-drawing.svelte';
	import { cn } from '#lib/utils.js';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	const first = $derived(page.route.id === '/sign-in');
</script>

<div class="flex min-h-dvh flex-col lg:grid lg:grid-cols-[minmax(0,1fr)_minmax(22rem,34%)]">
	<div
		class={cn(
			'flex-col overflow-hidden lg:flex lg:flex-col-reverse lg:justify-center lg:gap-12 lg:px-[7%]',
			first ? 'flex' : 'hidden'
		)}
	>
		<div class="-mx-[14%] pt-10 lg:mx-0 lg:max-w-3xl lg:pt-0">
			<BikeDrawing
				drawing="gravel"
				parts={[{ id: 'chain', drawn: 'chain', status: 'due' as const }]}
			/>
		</div>
		<p
			class="mx-auto w-full max-w-md px-4 pt-7 text-[2rem] leading-tight font-semibold tracking-tight lg:mx-0 lg:max-w-none lg:px-0 lg:pt-0 lg:text-[clamp(2.25rem,3.4vw,3.25rem)]"
		>
			Track every part.<br />Know when it’s done.
		</p>
	</div>
	<main
		class="mx-auto flex w-full max-w-md flex-1 flex-col px-4 pt-2 pb-8 lg:max-w-none lg:items-center lg:justify-center lg:bg-panel lg:p-10"
	>
		<div class="flex w-full flex-1 flex-col gap-5 lg:max-w-sm lg:flex-none">
			{@render children()}
		</div>
	</main>
</div>
