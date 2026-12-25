/**
 * The bikes and parts of the demo garage. Only parts that really fit each
 * other: freehub body and cassette, chain and speeds, brake pads and
 * calipers, rotor mount and hub, tire and rim. `catalog` names the entry in
 * our catalog as "<brand> <model>"; its interfaces say the same.
 */
import type { components } from '../../src/lib/api/schema';

type Schemas = components['schemas'];

export type BikeKey = 'gravel' | 'road' | 'hardtail' | 'fully';

export interface Part {
	/** Where it hangs on its parent; also its place in the part's path. */
	slot: string;
	type: Schemas['ComponentType'];
	name: string;
	brand?: string;
	model?: string;
	subtype?: string;
	catalog?: string;
	parts?: Part[];
}

export interface DemoBike {
	name: string;
	brand: string;
	model: string;
	type: Schemas['BikeType'];
	price: string;
	/** Ridden before the rider started tracking. */
	earlier: { km: number; hours: number };
	parts: Part[];
}

const rotor = (size: 140 | 160 | 180, mount: '6-bolt' | 'Center Lock', model: string): Part => ({
	slot: 'rotor',
	type: 'rotor',
	name: `Rotor ${String(size)} mm`,
	brand: mount === '6-bolt' ? 'SRAM' : 'Shimano',
	model: `${model}, ${String(size)} mm`,
	catalog: `Generic ${String(size)} mm ${mount} rotor`
});

const freehub = (body: 'HG' | 'Micro Spline' | 'XD'): Part => ({
	slot: 'freehub',
	type: 'freehub',
	name: 'Freehub',
	brand: 'DT Swiss',
	model: `Ratchet, ${body}`,
	catalog: `Generic ${body} freehub body`
});

const tire = (name: string, brand: string, model: string): Part => ({
	slot: 'tire',
	type: 'tire',
	name,
	brand,
	model,
	catalog: 'Generic 700C tubeless tire'
});

/** Fitted with the bike and never swapped, unlike the pads in them. */
const brakes = (brand: string, model: string): Part[] =>
	(['front', 'rear'] as const).map((end) => ({
		slot: `brake_${end}`,
		type: 'brake',
		name: end === 'front' ? 'Front brake' : 'Rear brake',
		brand,
		model
	}));

const pads = (brand: string, model: string): Part[] =>
	(['front', 'rear'] as const).map((end) => ({
		slot: `pads_${end}`,
		type: 'pads',
		name: end === 'front' ? 'Front brake pads' : 'Rear brake pads',
		brand,
		model,
		catalog: 'Generic Organic disc brake pads'
	}));

const headset: Part = { slot: 'headset', type: 'headset', name: 'Headset' };

const threadedBottomBracket = (brand: string, model: string): Part => ({
	slot: 'bottom_bracket',
	type: 'bottom_bracket',
	name: 'Bottom bracket',
	brand,
	model,
	catalog: 'Generic BSA bottom bracket'
});

const microSplineCassette = (brand: string, model: string): Part => ({
	slot: 'cassette',
	type: 'cassette',
	name: 'Cassette 10-51',
	brand,
	model,
	catalog: 'Generic 12-speed Micro Spline cassette'
});

/** Chains by the bike they run on; the gravel bike rotates two. */
export const chains = {
	gravelA: chain('Chain A', 'Shimano', 'CN-M8100'),
	gravelB: chain('Chain B', 'Shimano', 'CN-M8100'),
	gravelSpare: chain('Chain C (new)', 'Shimano', 'CN-M8100'),
	roadOld: chain('Road chain 1', 'Shimano', 'CN-M8100'),
	road: chain('Road chain 2', 'Shimano', 'CN-M8100'),
	hardtail: chain('Chain', 'Shimano', 'CN-M6100'),
	fully: chain('Chain', 'SRAM', 'GX Eagle')
};

function chain(name: string, brand: string, model: string): Part {
	return { slot: 'chain', type: 'chain', name, brand, model, catalog: `${brand} ${model}` };
}

export const bikes: Record<BikeKey, DemoBike> = {
	gravel: {
		name: 'Gravel',
		brand: 'Canyon',
		model: 'Grizl CF SL',
		type: 'gravel',
		price: '2899.00',
		earlier: { km: 3100, hours: 145 },
		// Shimano GRX 1×12 (RX822): 10-51 cassette, flat mount brakes.
		parts: [
			{
				slot: 'rear_wheel',
				type: 'rear_wheel',
				name: 'Rear wheel',
				brand: 'DT Swiss',
				model: 'GR 1600 SPLINE 25',
				parts: [
					tire('Rear tire', 'Schwalbe', 'G-One R 45-622'),
					microSplineCassette('Shimano', 'CS-M8100-12'),
					freehub('Micro Spline'),
					rotor(160, 'Center Lock', 'RT-MT800')
				]
			},
			{
				slot: 'fork',
				type: 'fork',
				name: 'Fork',
				brand: 'Canyon',
				model: 'Carbon, rigid',
				subtype: 'rigid',
				parts: [
					{
						slot: 'front_wheel',
						type: 'front_wheel',
						name: 'Front wheel',
						brand: 'DT Swiss',
						model: 'GR 1600 SPLINE 25',
						parts: [
							tire('Front tire', 'Schwalbe', 'G-One R 45-622'),
							rotor(160, 'Center Lock', 'RT-MT800')
						]
					}
				]
			},
			{
				slot: 'bottom_bracket',
				type: 'bottom_bracket',
				name: 'Bottom bracket',
				brand: 'Shimano',
				model: 'SM-BB72-41B',
				catalog: 'Generic BB86 bottom bracket'
			},
			...brakes('Shimano', 'GRX BR-RX820'),
			...pads('Shimano', 'L05A-RF'),
			headset
		]
	},
	road: {
		name: 'Road',
		brand: 'Specialized',
		model: 'Tarmac SL7',
		type: 'road',
		price: '4200.00',
		earlier: { km: 5200, hours: 190 },
		// Shimano Ultegra 2×12 (R8100).
		parts: [
			{
				slot: 'rear_wheel',
				type: 'rear_wheel',
				name: 'Rear wheel',
				brand: 'DT Swiss',
				model: 'E 1800 SPLINE 30',
				parts: [
					tire('Rear tire', 'Continental', 'Grand Prix 5000 S TR 28-622'),
					{
						slot: 'cassette',
						type: 'cassette',
						name: 'Cassette 11-34',
						brand: 'Shimano',
						model: 'CS-R8101-12',
						catalog: 'Generic 12-speed HG cassette'
					},
					freehub('HG'),
					rotor(140, 'Center Lock', 'RT-CL800')
				]
			},
			{
				slot: 'fork',
				type: 'fork',
				name: 'Fork',
				brand: 'Specialized',
				model: 'FACT carbon, rigid',
				subtype: 'rigid',
				parts: [
					{
						slot: 'front_wheel',
						type: 'front_wheel',
						name: 'Front wheel',
						brand: 'DT Swiss',
						model: 'E 1800 SPLINE 30',
						parts: [
							tire('Front tire', 'Continental', 'Grand Prix 5000 S TR 28-622'),
							rotor(160, 'Center Lock', 'RT-CL800')
						]
					}
				]
			},
			threadedBottomBracket('Shimano', 'SM-BBR60'),
			...brakes('Shimano', 'Ultegra BR-R8170'),
			...pads('Shimano', 'L05A-RF'),
			headset
		]
	},
	hardtail: {
		name: 'Hardtail',
		brand: 'Santa Cruz',
		model: 'Chameleon 29',
		type: 'hardtail',
		price: '2499.00',
		earlier: { km: 2400, hours: 165 },
		// Shimano Deore 1×12 (M6100), 130 mm travel.
		parts: [
			{
				slot: 'rear_wheel',
				type: 'rear_wheel',
				name: 'Rear wheel',
				brand: 'DT Swiss',
				model: 'M 1900 SPLINE 30',
				parts: [
					tire('Rear tire', 'Schwalbe', 'Nobby Nic 29×2.40'),
					microSplineCassette('Shimano', 'CS-M6100-12'),
					freehub('Micro Spline'),
					rotor(180, 'Center Lock', 'SM-RT64')
				]
			},
			{
				slot: 'fork',
				type: 'fork',
				name: 'Fork',
				brand: 'RockShox',
				model: 'Recon Gold RL 130 mm',
				subtype: 'air',
				parts: [
					{
						slot: 'front_wheel',
						type: 'front_wheel',
						name: 'Front wheel',
						brand: 'DT Swiss',
						model: 'M 1900 SPLINE 30',
						parts: [
							tire('Front tire', 'Schwalbe', 'Nobby Nic 29×2.40'),
							rotor(180, 'Center Lock', 'SM-RT64')
						]
					}
				]
			},
			threadedBottomBracket('Shimano', 'BB-MT501'),
			...brakes('Shimano', 'Deore BR-M6100'),
			...pads('Shimano', 'G03S'),
			headset
		]
	},
	fully: {
		name: 'Trail bike',
		brand: 'Santa Cruz',
		model: 'Hightower',
		type: 'full_suspension',
		price: '5299.00',
		earlier: { km: 900, hours: 78 },
		// SRAM GX Eagle 1×12, Code brakes, 150 mm fork.
		parts: [
			{
				slot: 'rear_wheel',
				type: 'rear_wheel',
				name: 'Rear wheel',
				brand: 'DT Swiss',
				model: 'EX 1700 SPLINE 30',
				parts: [
					tire('Rear tire', 'Maxxis', 'Minion DHR II 29×2.40 WT'),
					{
						slot: 'cassette',
						type: 'cassette',
						name: 'Cassette 10-52',
						brand: 'SRAM',
						model: 'XG-1275 Eagle',
						catalog: 'Generic 12-speed XD cassette'
					},
					freehub('XD'),
					rotor(180, '6-bolt', 'CenterLine')
				]
			},
			{
				slot: 'fork',
				type: 'fork',
				name: 'Fork',
				brand: 'RockShox',
				model: 'Lyrik Ultimate 150 mm',
				subtype: 'air',
				parts: [
					{
						slot: 'front_wheel',
						type: 'front_wheel',
						name: 'Front wheel',
						brand: 'DT Swiss',
						model: 'EX 1700 SPLINE 30',
						parts: [
							tire('Front tire', 'Maxxis', 'Minion DHF 29×2.50 WT'),
							rotor(180, '6-bolt', 'CenterLine')
						]
					}
				]
			},
			{
				slot: 'rear_shock',
				type: 'rear_shock',
				name: 'Rear shock',
				brand: 'RockShox',
				model: 'Super Deluxe Ultimate',
				subtype: 'air'
			},
			threadedBottomBracket('SRAM', 'DUB BSA 73 mm'),
			...brakes('SRAM', 'Code R'),
			...pads('SRAM', 'Code, organic'),
			headset
		]
	}
};

/** A second pair of wheels with faster tires, for the gravel bike in dry months. */
export const fastWheels: { rear: Part; front: Part } = {
	rear: {
		slot: 'rear_wheel',
		type: 'rear_wheel',
		name: 'Fast rear wheel',
		brand: 'DT Swiss',
		model: 'GR 1600 SPLINE 25',
		parts: [
			tire('Fast rear tire', 'Continental', 'Terra Speed 40-622'),
			microSplineCassette('Shimano', 'CS-M7100-12'),
			freehub('Micro Spline'),
			rotor(160, 'Center Lock', 'RT-MT800')
		]
	},
	front: {
		slot: 'front_wheel',
		type: 'front_wheel',
		name: 'Fast front wheel',
		brand: 'DT Swiss',
		model: 'GR 1600 SPLINE 25',
		parts: [
			tire('Fast front tire', 'Continental', 'Terra Speed 40-622'),
			rotor(160, 'Center Lock', 'RT-MT800')
		]
	}
};
