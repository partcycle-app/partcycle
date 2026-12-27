import { describe, expect, it } from 'vitest';
import { cn } from './utils.js';

describe('cn', () => {
	it('keeps our font sizes next to text colours', () => {
		expect(cn('text-small text-muted-foreground', 'text-primary-foreground')).toBe(
			'text-small text-primary-foreground'
		);
		expect(cn('text-small', 'text-lead')).toBe('text-lead');
	});
});
