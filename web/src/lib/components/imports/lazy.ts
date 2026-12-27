import { LazyView } from '#lib/shared/lazy-view.svelte.js';
import { wide } from '#lib/shared/wide.js';

/** The views of this area that only wide screens load. */
export const wideImport = new LazyView(wide, () => import('./wide-import.svelte'));
