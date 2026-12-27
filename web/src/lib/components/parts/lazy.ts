import { LazyView } from '#lib/shared/lazy-view.svelte.js';
import { wide } from '#lib/shared/wide.js';

/** The views of this area that only wide screens load. */
export const widePart = new LazyView(wide, () => import('./wide-part.svelte'));
export const partsWithPane = new LazyView(wide, () => import('./parts-with-pane.svelte'));
