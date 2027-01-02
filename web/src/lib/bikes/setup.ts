import type { components } from '#lib/api/schema.js';
import { makeOfItem, type Make } from '#lib/parts/make.js';
import { groupBySlot, type GroupKey, groupLabels, groupOrder } from '#lib/parts/labels.js';
import { dayProblem, startOfDay } from '#lib/shared/day.js';
import {
	distanceUnit,
	formatDistance,
	formatShortDate,
	parseDistance,
	type UnitSystem
} from '#lib/shared/format.js';
import { subtypeLabel } from '#lib/shared/subtypes.js';

type CatalogBuild = components['schemas']['CatalogBuild'];
type CatalogItem = components['schemas']['CatalogItem'];
type ComponentType = components['schemas']['ComponentType'];
type Subtype = components['schemas']['Subtype'];

/** One part of the build in the setup guide, ticked or not. */
export interface SetupPart {
	/** Slot path from the bike, e.g. `front_wheel/tire`. */
	path: string;
	/** Path of the part it is mounted on, `null` for the bike. */
	parent: string | null;
	type: ComponentType;
	subtype: Subtype | null;
	/** e.g. "Front tire" */
	name: string;
	group: GroupKey;
	/** The build offers it unticked (wheel bearings). */
	optional: boolean;
	selected: boolean;
	/** The day it was mounted, from a date input; empty: like the part it hangs on. */
	mountedOn: string;
	/** What it had ridden before, as typed; empty: the usual. */
	riddenBefore: string;
	/** Brand and model, as typed or picked. */
	make: Make;
	/** What the build says it is. */
	built: { make: Make; subtype: Subtype | null };
}

/** The group of the innermost slot on the path that has one, as in the part tree. */
function groupOf(path: string): GroupKey {
	const slot = path.split('/').findLast((key) => key in groupBySlot);
	return groupBySlot[slot ?? ''] ?? 'frame';
}

/** The build's parts as the guide shows them: optional ones unticked. */
export function setupParts(build: CatalogBuild, items: CatalogItem[]): SetupPart[] {
	return build.parts.map((part) => {
		const item = items.find(({ id }) => id === part.catalog_item_id);
		const make = item === undefined ? { brand: '', model: '' } : makeOfItem(item);
		const cut = part.path.lastIndexOf('/');
		return {
			path: part.path,
			parent: cut === -1 ? null : part.path.slice(0, cut),
			type: part.type,
			subtype: part.subtype,
			name: part.name,
			group: groupOf(part.path),
			optional: part.optional,
			selected: !part.optional,
			mountedOn: '',
			riddenBefore: '',
			make,
			built: { make, subtype: part.subtype }
		};
	});
}

/** The part and everything it hangs on, up to the bike. */
function withParents(part: SetupPart, parts: SetupPart[]): SetupPart[] {
	const line: SetupPart[] = [];
	let current: SetupPart | undefined = part;
	while (current !== undefined) {
		line.push(current);
		const { parent }: SetupPart = current;
		current = parent === null ? undefined : parts.find((p) => p.path === parent);
	}
	return line;
}

/** Whether a part is added: ticked, and so is everything it hangs on. */
export function isAdded(part: SetupPart, parts: SetupPart[]): boolean {
	return withParents(part, parts).every((p) => p.selected);
}

export const isEmpty = ({ brand, model }: Make): boolean =>
	brand.trim() === '' && model.trim() === '';

/** The same part on the other wheel or brake, `null` if there is none. */
export function otherSide(part: SetupPart, parts: SetupPart[]): SetupPart | null {
	const path = part.path.replace(/front|rear/, (side) => (side === 'front' ? 'rear' : 'front'));
	return path === part.path ? null : (parts.find((p) => p.path === path) ?? null);
}

/** What forks and shocks are next to their name; the others say it in their model. */
export function suspensionLabel({ type, subtype }: SetupPart): string | null {
	const suspension = type === 'fork' || type === 'rear_shock';
	return suspension && subtype !== null ? subtypeLabel(subtype) : null;
}

/** The day a part was mounted, its own or that of the part it came with; empty: the usual. */
export function mountedDay(part: SetupPart, parts: SetupPart[]): string {
	return withParents(part, parts).find((p) => p.mountedOn !== '')?.mountedOn ?? '';
}

/** Since when parts without a day of their own count, in words. */
export interface UsualStart {
	/** "Today", "First ride" */
	label: string;
	/** What counts for such a part. */
	note: string;
	/** What counts on top of a distance of its own, e.g. "all rides of the bike". */
	rides: string;
}

/** What counts for a part, in one sentence. */
export function startNote(
	part: SetupPart,
	parts: SetupPart[],
	usual: UsualStart,
	units: UnitSystem,
	now: Date
): string {
	const day = mountedDay(part, parts);
	const since = day === '' ? null : formatShortDate(startOfDay(day), now);
	const before = parseDistance(part.riddenBefore, units);
	if (part.riddenBefore.trim() !== '' && before !== null) {
		const rides = since === null ? usual.rides : `all rides since ${since}`;
		return `${formatDistance(before, units)} plus ${rides}.`;
	}
	return since === null ? usual.note : `All rides since ${since} count.`;
}

/** What is wrong with a part's own start. */
export function startProblem(
	part: SetupPart,
	units: UnitSystem,
	now: Date
): { field: 'day' | 'ridden'; message: string } | null {
	const day = part.mountedOn === '' ? null : dayProblem(part.mountedOn, now);
	if (day !== null) {
		return { field: 'day', message: day };
	}
	return parseDistance(part.riddenBefore, units) === null
		? {
				field: 'ridden',
				message: `Enter a distance in ${distanceUnit(units)}, or leave it empty.`
			}
		: null;
}

export interface PartGroupPlan {
	key: GroupKey;
	label: string;
	parts: SetupPart[];
}

/** Parts in the part tree's group order, for "Check the parts". */
export function groupParts(parts: SetupPart[]): PartGroupPlan[] {
	return groupOrder
		.map((key) => ({
			key,
			label: groupLabels[key],
			parts: parts.filter((part) => part.group === key)
		}))
		.filter((group) => group.parts.length > 0);
}
