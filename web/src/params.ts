import { partActions, type PartAction } from '#lib/parts/part-action.js';
import { defineParams } from '@sveltejs/kit/params';

/** Part actions have a screen of their own on phones; on wide screens it leads to the pane. */
export const params = defineParams({
	action: (param: string): PartAction | undefined => partActions.find((a) => a === param)
});
