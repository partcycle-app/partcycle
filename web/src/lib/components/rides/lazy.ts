import { LazyView } from '#lib/shared/lazy-view.svelte.js';
import { wide } from '#lib/shared/wide.js';

/** The views of this area that only wide screens load. */
export const wideRides = new LazyView(wide, () => import('./wide-rides.svelte'));
export const wideBikeRides = new LazyView(wide, () => import('./wide-bike-rides.svelte'));
