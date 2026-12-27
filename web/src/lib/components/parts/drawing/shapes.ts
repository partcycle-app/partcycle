import type { components } from '#lib/api/schema.js';
import type { DrawnPart } from '#lib/parts/drawn.js';

/** Side views the bike page can draw: one per bike type. */
export type BikeDrawing = components['schemas']['BikeType'];

/** Fits all four drawings. */
export const viewBox = '6 8 684 374';

/** One stroke that redraws a part in another colour. */
export interface Shape {
	d: string;
	width: number;
	/** Filled as well as outlined. */
	fill?: boolean;
	/** Drawn below the frame, like the wheels. */
	behind?: boolean;
}

interface Point {
	x: number;
	y: number;
}

/** The measures of a drawing that its parts are built from. */
interface Geometry {
	rear: Point;
	front: Point;
	/** Radius and width of the tire and of the rim inside it. */
	tire: [number, number];
	rim: [number, number];
	rotor: number;
	cassette: number;
	/** Bottom bracket and radius of the chainring around it. */
	crank: Point & { ring: number };
	/** Upper and lower jockey wheel of the derailleur. */
	upper: Point;
	lower: Point & { r: number };
	/** Head tube, top to bottom. */
	head: [Point, Point];
	pads: Point;
	fork: Shape[];
	shock?: Shape[];
}

const geometry: Record<BikeDrawing, Geometry> = {
	road: {
		rear: { x: 158, y: 258 },
		front: { x: 530, y: 260 },
		tire: [119, 8],
		rim: [104, 22],
		rotor: 24,
		cassette: 20,
		crank: { x: 318, y: 284, ring: 34 },
		upper: { x: 159, y: 283.5 },
		lower: { x: 152.3, y: 303, r: 9 },
		head: [
			{ x: 460, y: 80 },
			{ x: 479, y: 142 }
		],
		pads: { x: 506, y: 245 },
		fork: [{ d: 'M466 136L492 134L536 260L524 262Z', width: 3, fill: true }]
	},
	gravel: {
		rear: { x: 150, y: 254 },
		front: { x: 540, y: 254 },
		tire: [118.5, 15],
		rim: [102.5, 17],
		rotor: 26,
		cassette: 28,
		crank: { x: 310, y: 282, ring: 31 },
		upper: { x: 150.6, y: 282.1 },
		lower: { x: 143, y: 304.2, r: 9 },
		head: [
			{ x: 452, y: 64 },
			{ x: 469, y: 118 }
		],
		pads: { x: 516, y: 239 },
		fork: [{ d: 'M457 114L482 112L546 254L534 256Z', width: 3, fill: true }]
	},
	hardtail: {
		rear: { x: 140, y: 250 },
		front: { x: 552, y: 250 },
		tire: [120, 20],
		rim: [106.5, 7],
		rotor: 28,
		cassette: 32,
		crank: { x: 293, y: 268, ring: 26 },
		upper: { x: 140.4, y: 279.4 },
		lower: { x: 132.3, y: 302.8, r: 9.5 },
		head: [
			{ x: 466, y: 63 },
			{ x: 484, y: 102 }
		],
		pads: { x: 528, y: 233 },
		fork: [
			{ d: 'M484 102L514.6 168.6', width: 12 },
			{ d: 'M483.3 100.5L487.7 110.1', width: 24 },
			{ d: 'M508.5 155.3L552 250', width: 17 }
		]
	},
	full_suspension: {
		rear: { x: 138, y: 250 },
		front: { x: 557, y: 250 },
		tire: [119, 20],
		rim: [105.5, 7],
		rotor: 28,
		cassette: 32,
		crank: { x: 295, y: 266, ring: 26 },
		upper: { x: 138.4, y: 279.4 },
		lower: { x: 130.3, y: 302.8, r: 9.5 },
		head: [
			{ x: 461.2, y: 66.1 },
			{ x: 482, y: 106 }
		],
		pads: { x: 533, y: 233 },
		fork: [
			{ d: 'M482 106L515.8 170.8', width: 12 },
			{ d: 'M481.3 104.6L486.1 113.9', width: 24 },
			{ d: 'M509 157.8L557 250', width: 17 }
		],
		shock: [
			{ d: 'M290 172L317.9 158.5', width: 10 },
			{ d: 'M313.6 160.6L349.5 143.2', width: 20 }
		]
	}
};

const n = (value: number): string => String(Math.round(value * 10) / 10);

function circle({ x, y }: Point, r: number): string {
	return `M${n(x - r)} ${n(y)}a${n(r)} ${n(r)} 0 1 0 ${n(2 * r)} 0a${n(r)} ${n(r)} 0 1 0 ${n(-2 * r)} 0Z`;
}

/** Around chainring, both jockey wheels and cassette, as the chain runs. */
export function chainPath(drawing: BikeDrawing): string {
	const { rear, cassette, crank, upper, lower } = geometry[drawing];
	const { ring } = crank;
	const { r } = lower;
	return [
		`M${n(rear.x + 2)} ${n(rear.y - cassette)}`,
		`L${n(crank.x)} ${n(crank.y - ring)}`,
		`A${n(ring)} ${n(ring)} 0 0 1 ${n(crank.x)} ${n(crank.y + ring)}`,
		`L${n(lower.x)} ${n(lower.y + r)}`,
		`C${n(lower.x - 1.4 * r)} ${n(lower.y + r)} ${n(lower.x - 1.5 * r)} ${n(lower.y - r / 2)} ${n(lower.x - r / 2)} ${n(lower.y - 0.8 * r)}`,
		`L${n(upper.x + 0.4)} ${n(upper.y + r)}`,
		`C${n(upper.x + r)} ${n(upper.y + r / 2)} ${n(upper.x + 0.8 * r)} ${n(upper.y)} ${n(rear.x)} ${n(rear.y + cassette)}`,
		`A${n(cassette)} ${n(cassette)} 0 0 1 ${n(rear.x + 2)} ${n(rear.y - cassette)}Z`
	].join('');
}

/** A brake pad, turned to follow the rotor. */
function pad({ x, y }: Point): Shape[] {
	return [{ d: `M${n(x + 2.4)} ${n(y - 6.6)}L${n(x - 2.4)} ${n(y + 6.6)}`, width: 13 }];
}

/** How a part is drawn on this bike; empty when the drawing doesn't show it. */
export function shapesOf(drawing: BikeDrawing, part: DrawnPart): Shape[] {
	const g = geometry[drawing];
	switch (part) {
		case 'chain':
			return [{ d: chainPath(drawing), width: 7 }];
		case 'cassette':
			return [{ d: circle(g.rear, g.cassette - 1), width: 2, fill: true }];
		case 'bottom_bracket':
			return [{ d: circle(g.crank, 11), width: 2, fill: true }];
		case 'headset': {
			const [top, bottom] = g.head;
			const dx = (bottom.x - top.x) * 0.16;
			const dy = (bottom.y - top.y) * 0.16;
			return [
				{ d: `M${n(top.x)} ${n(top.y)}l${n(dx)} ${n(dy)}`, width: 24 },
				{ d: `M${n(bottom.x)} ${n(bottom.y)}l${n(-dx)} ${n(-dy)}`, width: 24 }
			];
		}
		case 'fork':
			return g.fork;
		case 'rear_shock':
			return g.shock ?? [];
		case 'pads_front':
			return pad(g.pads);
		case 'pads_rear':
			// Mirrored to the seat stay side, where the rear caliper sits.
			return pad({ x: g.rear.x - (g.pads.x - g.front.x), y: g.rear.y + (g.pads.y - g.front.y) });
		case 'front_tire':
		case 'rear_tire':
			return [{ d: circle(hub(g, part), g.tire[0]), width: g.tire[1], behind: true }];
		case 'front_wheel':
		case 'rear_wheel':
			return [{ d: circle(hub(g, part), g.rim[0]), width: g.rim[1], behind: true }];
		case 'front_rotor':
		case 'rear_rotor':
			return [{ d: circle(hub(g, part), g.rotor), width: 7, behind: part === 'front_rotor' }];
		case 'front_hub':
		case 'rear_hub':
			return [{ d: circle(hub(g, part), 9), width: 2, fill: true }];
	}
}

function hub(g: Geometry, part: DrawnPart): Point {
	return part.startsWith('front') ? g.front : g.rear;
}
