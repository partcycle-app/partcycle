import { defineParams } from '@sveltejs/kit/params';

/** Part actions that get their own screen (service sheet, swap, unmount). */
const actions = ['service', 'swap', 'unmount'] as const;
export type PartAction = (typeof actions)[number];

export const params = defineParams({
	action: (param: string): PartAction | undefined => actions.find((a) => a === param)
});
