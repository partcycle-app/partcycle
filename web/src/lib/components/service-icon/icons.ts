import {
	ArrowsLeftRightIcon,
	EyeIcon,
	MinusCircleIcon,
	PlusCircleIcon,
	RulerIcon,
	SyringeIcon,
	ToolboxIcon
} from 'phosphor-svelte';
import type { Happening } from '#lib/service/service.js';

/** Files in design/icons/ that stand for a service. */
export type ServiceIconName =
	| 'air-can'
	| 'clean'
	| 'damper'
	| 'grease'
	| 'lower-legs'
	| 'lube'
	| 'ratchet'
	| 'sealant'
	| 'truing'
	| 'wax';

/** Our own icon by its name, or a general one. */
export const iconOf: Record<Happening, ServiceIconName | typeof EyeIcon> = {
	wax: 'wax',
	lube: 'lube',
	clean: 'clean',
	sealant_refresh: 'sealant',
	brake_bleed: SyringeIcon,
	pad_check: EyeIcon,
	check: EyeIcon,
	replace: ArrowsLeftRightIcon,
	truing: 'truing',
	hub_service: 'grease',
	freehub_service: 'ratchet',
	overhaul: ToolboxIcon,
	lower_leg_service: 'lower-legs',
	air_can_service: 'air-can',
	damper_service: 'damper',
	measure: RulerIcon,
	mounted: PlusCircleIcon,
	unmounted: MinusCircleIcon
};
