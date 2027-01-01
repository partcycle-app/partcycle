import type { components } from '#lib/api/schema.js';

type Subtype = components['schemas']['Subtype'];

const subtypeLabels: Record<Subtype, string> = {
	cartridge: 'Cartridge',
	angular_contact: 'Angular contact',
	cup_and_cone: 'Cup and cone',
	tubeless: 'Tubeless',
	clincher: 'Clincher',
	tubular: 'Tubular',
	organic: 'Organic',
	sintered: 'Sintered',
	semi_metallic: 'Semi-metallic',
	one_piece: 'One-piece',
	two_piece: 'Two-piece',
	pawl: 'Pawl',
	ratchet: 'Ratchet',
	threaded: 'Threaded',
	press_fit: 'Press-fit',
	hot_wax: 'Hot wax',
	drip_wax: 'Drip wax',
	dry: 'Dry',
	wet: 'Wet',
	air: 'Air',
	coil: 'Coil',
	rigid: 'Rigid'
};

/** "Air", "Hot wax". */
export function subtypeLabel(subtype: Subtype): string {
	return subtypeLabels[subtype];
}
