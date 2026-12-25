import type { Component, ComponentProps } from 'svelte';
import { DotsThreeIcon, HouseIcon, PackageIcon, PathIcon } from 'phosphor-svelte';

export interface NavItem {
	/** Route id, for resolve(). */
	route: '/(app)' | '/(app)/rides' | '/(app)/parts' | '/(app)/more';
	/** Path prefix that marks the item as current. */
	path: '/' | '/rides' | '/parts' | '/more';
	/** More prefixes that belong to the item (bike pages sit under Garage). */
	also?: string[];
	label: string;
	icon: Component<ComponentProps<typeof HouseIcon>>;
	/** More's filled glyph reads as a block, so it stays bold when active. */
	activeWeight: 'fill' | 'bold';
}

/** The tab bar of phones and tablets; wide screens have the sidebar. */
export const navItems: NavItem[] = [
	{
		route: '/(app)',
		path: '/',
		also: ['/bikes/'],
		label: 'Garage',
		icon: HouseIcon,
		activeWeight: 'fill'
	},
	{ route: '/(app)/rides', path: '/rides', label: 'Rides', icon: PathIcon, activeWeight: 'fill' },
	{
		route: '/(app)/parts',
		path: '/parts',
		label: 'Parts',
		icon: PackageIcon,
		activeWeight: 'fill'
	},
	{ route: '/(app)/more', path: '/more', label: 'More', icon: DotsThreeIcon, activeWeight: 'bold' }
];

export function isActive(item: NavItem, pathname: string): boolean {
	if (item.also?.some((prefix) => pathname.startsWith(prefix)) === true) {
		return true;
	}
	return item.path === '/' ? pathname === '/' : pathname.startsWith(item.path);
}
