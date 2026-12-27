import { resolve } from '$app/paths';
import type { PartAction } from '#lib/parts/part-action.js';
import { onPlainClick } from '#lib/utils.js';

/** Opens a form in place instead of its sheet. */
export type OnAction = (action: PartAction, kind: string | null, pushBack?: boolean) => void;

export interface ActionLink {
	href: string;
	onclick: ((event: MouseEvent) => void) | undefined;
}

/** Links to the forms of a part: to their sheets, or with `onaction` in place. */
export function actionLinks(id: string, onaction: OnAction | undefined) {
	return (action: PartAction, kind: string | null = null, pushBack = false): ActionLink => {
		const query = [
			...(kind === null ? [] : [`kind=${encodeURIComponent(kind)}`]),
			...(pushBack ? ['push'] : [])
		].join('&');
		const path = resolve('/(app)/parts/[id]/[action=action]', { id, action });
		return {
			href: query === '' ? path : `${path}?${query}`,
			onclick:
				onaction &&
				onPlainClick(() => {
					onaction(action, kind, pushBack);
				})
		};
	};
}
