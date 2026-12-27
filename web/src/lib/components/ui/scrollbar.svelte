<!--
  Our own scrollbar for a mouse: a thin thumb over the content that takes no
  room and grows under the pointer. Scrolling itself stays the browser's, so
  the wheel and the keys work as ever. The parent places it; the browser's own
  bar is hidden in layout.css, for the page and with `scroll-area`.
-->
<script lang="ts">
	import { scrollTopAt, thumbOf, type Measure } from '#lib/shared/scrollbar.js';
	import { cn } from '#lib/utils.js';

	let {
		target,
		class: className
	}: {
		/** What it scrolls; the page if left out. */
		target?: HTMLElement | undefined;
		class?: string;
	} = $props();

	let track: HTMLElement | undefined = $state();
	let thumb: HTMLElement | undefined = $state();
	/** Pointer position on the thumb while it is dragged. */
	let held: number | null = null;

	const area = $derived(target ?? document.documentElement);

	function measure(): Measure {
		return { view: area.clientHeight, content: area.scrollHeight, top: area.scrollTop };
	}

	// Straight to the elements: it runs on every scroll event.
	function place(): void {
		if (track === undefined || thumb === undefined) {
			return;
		}
		const now = measure();
		const next = thumbOf(now);
		track.hidden = next === null;
		if (next !== null) {
			track.style.height = `${String(now.view)}px`;
			thumb.style.height = `${String(next.size)}px`;
			thumb.style.transform = `translateY(${String(next.offset)}px)`;
		}
	}

	$effect(() => {
		const scrolled = area;
		const source = target ?? document;
		const sizes = new ResizeObserver(place);
		function watch(): void {
			sizes.disconnect();
			sizes.observe(scrolled);
			for (const child of scrolled.children) {
				sizes.observe(child);
			}
		}
		const children = new MutationObserver(watch);
		watch();
		children.observe(scrolled, { childList: true });
		source.addEventListener('scroll', place, { passive: true });
		window.addEventListener('resize', place);
		return () => {
			sizes.disconnect();
			children.disconnect();
			source.removeEventListener('scroll', place);
			window.removeEventListener('resize', place);
		};
	});

	function drag(event: PointerEvent): void {
		if (held !== null && track !== undefined) {
			const at = event.clientY - track.getBoundingClientRect().top - held;
			area.scrollTo({ top: scrollTopAt(at, measure()), behavior: 'instant' });
		}
	}

	function grab(event: PointerEvent): void {
		const now = thumbOf(measure());
		if (event.button !== 0 || track === undefined || now === null) {
			return;
		}
		// No text selection, and the focus stays where it is.
		event.preventDefault();
		track.setPointerCapture(event.pointerId);
		const at = event.clientY - track.getBoundingClientRect().top - now.offset;
		// Next to the thumb: it jumps there and can be dragged on.
		held = at >= 0 && at <= now.size ? at : now.size / 2;
		drag(event);
	}

	function release(): void {
		held = null;
	}

	// The bar lies beside its area, not in it, so the wheel would move the page.
	function wheel(element: HTMLElement): (() => void) | undefined {
		if (target === undefined) {
			return undefined;
		}
		const scrolled = target;
		function turn(event: WheelEvent): void {
			if (!event.ctrlKey) {
				event.preventDefault();
				scrolled.scrollBy({ top: event.deltaY, behavior: 'instant' });
			}
		}
		element.addEventListener('wheel', turn, { passive: false });
		return () => {
			element.removeEventListener('wheel', turn);
		};
	}
</script>

<div
	bind:this={track}
	{@attach wheel}
	hidden
	aria-hidden="true"
	data-scrollbar
	onpointerdown={grab}
	onpointermove={drag}
	onpointerup={release}
	onpointercancel={release}
	class={cn('group/bar hidden w-3 touch-none mouse:block', className)}
>
	<div
		bind:this={thumb}
		class="absolute top-0 right-0.75 w-1 rounded-full bg-border-strong transition-[width,background-color] duration-150 group-hover/bar:w-2 group-hover/bar:bg-muted-foreground group-active/bar:bg-foreground motion-reduce:transition-none"
	></div>
</div>
