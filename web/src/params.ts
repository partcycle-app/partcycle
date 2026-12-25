import { defineParams } from '@sveltejs/kit/params';

/** Part actions that get their own screen (service sheet, swap, unmount, mount, retire, delete). */
const actions = ['service', 'swap', 'unmount', 'mount', 'retire', 'delete'] as const;
export type PartAction = (typeof actions)[number];

export const params = defineParams({
	action: (param: string): PartAction | undefined => actions.find((a) => a === param)
});
