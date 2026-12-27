import type { components } from '#lib/api/schema.js';
import type { WheelSide } from './drawn.js';

type Bike = components['schemas']['Bike'];
type Component = components['schemas']['Component'];

/** Looks up the bike a part is on, and the wheel it hangs on. */
export function placesOf(
	bikes: Bike[],
	parts: Component[]
): (id: string) => { bike: Bike | null; side: WheelSide | null } {
	const bikeById = new Map(bikes.map((bike) => [bike.id, bike]));
	const partById = new Map(parts.map((part) => [part.id, part]));
	return (id) => {
		let current = id;
		let side: WheelSide | null = null;
		// Mount trees are shallow; the bound only guards against bad data.
		for (let depth = 0; depth < 16; depth += 1) {
			const bike = bikeById.get(current);
			if (bike !== undefined) {
				return { bike, side };
			}
			const mount = partById.get(current)?.mount;
			if (mount === null || mount === undefined) {
				break;
			}
			if (mount.slot === 'front_wheel') {
				side = 'front';
			} else if (mount.slot === 'rear_wheel') {
				side = 'rear';
			}
			current = mount.parent_id;
		}
		return { bike: null, side: null };
	};
}
