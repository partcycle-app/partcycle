import { describe, expect, it } from 'vitest';
import { cn } from '../../../utils';
import { buttonVariants } from './variants';

describe('buttonVariants', () => {
	it.each(['default', 'lg', 'icon'] as const)('keeps the label colour in size %s', (size) => {
		const classes = cn(buttonVariants({ variant: 'default', size })).split(' ');
		expect(classes).toContain('text-primary-foreground');
	});

	it('uses the larger label of the main action', () => {
		const classes = cn(buttonVariants({ size: 'lg' })).split(' ');
		expect(classes).toContain('text-lead');
		expect(classes).not.toContain('text-body');
	});
});
