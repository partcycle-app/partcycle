import { describe, expect, it } from 'vitest';
import { cssValue, flatten, render } from './tokens.ts';

const colour = (hex: string, alpha?: number) => ({
	$value: {
		colorSpace: 'srgb',
		components: [0, 0, 0],
		hex,
		...(alpha === undefined ? {} : { alpha })
	}
});

describe('tokens', () => {
	it('passes $type down from groups', () => {
		const tokens = flatten({
			radius: { $type: 'dimension', md: { $value: { value: 8, unit: 'px' } } }
		});
		expect(tokens).toEqual([
			{ path: ['radius', 'md'], type: 'dimension', value: { value: 8, unit: 'px' } }
		]);
	});

	it('writes colours with alpha as 8-digit hex', () => {
		expect(cssValue({ path: ['c'], type: 'color', value: { hex: '#0D1014', alpha: 0 } })).toBe(
			'#0d101400'
		);
		expect(cssValue({ path: ['c'], type: 'color', value: { hex: '#0D1014', alpha: 1 } })).toBe(
			'#0d1014'
		);
	});

	it('quotes font families with spaces only', () => {
		expect(
			cssValue({ path: ['f'], type: 'fontFamily', value: ['JetBrains Mono', 'ui-monospace'] })
		).toBe("'JetBrains Mono', ui-monospace");
	});

	it('pairs light and dark colours', () => {
		const css = render(
			{ size: { $type: 'dimension', touch: { $value: { value: 44, unit: 'px' } } } },
			{ color: { $type: 'color', brand: colour('#9A5700') } },
			{ color: { $type: 'color', brand: colour('#F5A524') } }
		);
		expect(css).toContain('--token-size-touch: 44px;');
		expect(css).toContain('--token-color-brand: light-dark(#9a5700, #f5a524);');
	});

	it('refuses colours that exist in only one mode', () => {
		expect(() =>
			render(
				{},
				{ color: { $type: 'color', brand: colour('#9A5700') } },
				{ color: { $type: 'color', link: colour('#93C1F5') } }
			)
		).toThrow(/color.brand, color.link/);
	});
});
