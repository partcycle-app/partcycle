import { describe, expect, it } from 'vitest';
import { drawnAs } from '#lib/parts/drawn.js';
import { shapesOf, type BikeDrawing } from './shapes.js';

describe('shapesOf', () => {
	const drawings: BikeDrawing[] = ['road', 'gravel', 'hardtail', 'full_suspension'];

	it.each(drawings)('draws every part of the %s bike but a missing shock', (drawing) => {
		const drawn = [
			drawnAs('chain', 'chain', null),
			drawnAs('bottom_bracket', 'bottom_bracket', null),
			drawnAs('rear_wheel', 'rear_wheel', 'rear'),
			drawnAs('tire', 'tire', 'rear'),
			drawnAs('cassette', 'cassette', 'rear'),
			drawnAs('bearing', 'bearing_left', 'rear'),
			drawnAs('fork', 'fork', null),
			drawnAs('front_wheel', 'front_wheel', 'front'),
			drawnAs('pads', 'pads_front', null)
		];
		for (const part of drawn) {
			expect(part === null ? [] : shapesOf(drawing, part), String(part)).not.toEqual([]);
		}
		expect(shapesOf(drawing, 'rear_shock').length > 0).toBe(drawing === 'full_suspension');
	});
});
