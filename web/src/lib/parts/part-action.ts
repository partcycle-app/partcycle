import type { components } from '#lib/api/schema.js';
import type { Make } from './make.js';
import { findKind, placeKey } from './mounting.js';

type ComponentType = components['schemas']['ComponentType'];

/** What can be done to a part, in a sheet or in the pane of the wide bike page. */
export const partActions = [
	'service',
	'swap',
	'unmount',
	'mount',
	'retire',
	'delete',
	'edit',
	'remind'
] as const;
export type PartAction = (typeof partActions)[number];

/** A form that is open in the pane. */
export interface PaneForm {
	id: string;
	action: PartAction;
	/** The service to preselect. */
	kind: string | null;
	/** Opens the service form on its "Push back" tab. */
	pushBack?: boolean;
	/** The bike itself, for its own rules. */
	isBike?: boolean;
}

/** Query of a page with its pane that opens `form` there; `formOf` reads it. */
export function formQuery({ action, kind, pushBack = false }: Omit<PaneForm, 'id'>): string {
	return new URLSearchParams([
		['form', action],
		...(kind === null ? [] : [['kind', kind]]),
		...(pushBack ? [['push', '']] : [])
	]).toString();
}

/** The form that an address asks for on the page of `id`, `null` if none. */
export function formOf(search: URLSearchParams, id: string): PaneForm | null {
	const action = partActions.find((name) => name === search.get('form'));
	return action === undefined
		? null
		: { id, action, kind: search.get('kind'), pushBack: search.has('push') };
}

/** The form for a new part, open in the pane. */
export interface AddForm {
	action: 'add';
	type: ComponentType | null;
	subtype?: components['schemas']['Subtype'] | null;
	/** Brand and model picked before. */
	make?: Make;
	/** Key of the spot it goes to when that is settled (see `placeKey`). */
	place: string | null;
	/** The bike it goes to, when only the spot there is open. */
	bike?: string;
	/** Puts in a new part even if a spare is in stock. */
	fresh?: boolean;
}

/** Brand and model in an address of "Add part". */
export function makeFrom(search: Pick<URLSearchParams, 'get'>): Make {
	return { brand: search.get('brand') ?? '', model: search.get('model') ?? '' };
}

/** The form that an address of "Add part" asks for, `null` if it is about something else. */
export function addFormOf(search: URLSearchParams): AddForm | null {
	if (!search.has('add')) {
		return null;
	}
	const kind = findKind(search.get('type'), search.get('subtype'));
	const parent = search.get('parent');
	const slot = search.get('slot');
	return {
		action: 'add',
		type: kind?.type ?? null,
		subtype: kind?.subtype ?? null,
		make: makeFrom(search),
		// A spot is only settled for a known kind.
		place: kind === null || parent === null || slot === null ? null : placeKey(parent, slot),
		fresh: search.has('fresh')
	};
}
