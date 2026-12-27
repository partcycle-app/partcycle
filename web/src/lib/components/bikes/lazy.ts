import { LazyView } from '#lib/shared/lazy-view.svelte.js';
import { wide } from '#lib/shared/wide.js';

/** The views of this area that only wide screens load. */
export const wideParts = new LazyView(wide, () => import('./wide-parts.svelte'));
export const wideLog = new LazyView(wide, () => import('./wide-log.svelte'));
export const wideSetup = new LazyView(wide, () => import('./setup/wide-setup.svelte'));
export const wideBikeHeader = new LazyView(wide, () => import('./wide-bike-header.svelte'));
