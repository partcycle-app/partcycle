import { LazyView } from '#lib/shared/lazy-view.svelte.js';
import { besideMenu } from '#lib/shared/wide.js';

/** The views of this area that only wide screens load. */
export const sidebar = new LazyView(besideMenu, () => import('./sidebar.svelte'));
