import { defineParams } from '@sveltejs/kit/params';

/** Part actions that get their own screen (service sheet, swap, unmount, mount, retire, delete, edit, remind). */
const actions = [
	'service',
	'swap',
	'unmount',
	'mount',
	'retire',
	'delete',
	'edit',
	'remind'
] as const;
export type PartAction = (typeof actions)[number];

export const params = defineParams({
	action: (param: string): PartAction | undefined => actions.find((a) => a === param)
});
