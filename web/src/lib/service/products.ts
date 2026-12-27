import type { components } from '#lib/api/schema.js';
import { loadLubricants } from '#lib/shared/data.js';

type CatalogItem = components['schemas']['CatalogItem'];
type Service = components['schemas']['Service'];

/** What services can be done with, by id: "Silca Secret Chain Blend". */
export type ProductNames = ReadonlyMap<string, string>;

/** "Silca Secret Chain Blend"; "Hot wax" for the catalog's stand-in for any other. */
export function productName({
	brand,
	model,
	generic
}: Pick<CatalogItem, 'brand' | 'model' | 'generic'>): string {
	// Molten Speed Wax is brand and product in one.
	return generic || brand === model ? model : `${brand} ${model}`;
}

export async function loadProductNames(fetch: typeof globalThis.fetch): Promise<ProductNames> {
	const items = await loadLubricants(fetch);
	return new Map(items.map((item) => [item.id, productName(item)]));
}

export interface WaxOnChain {
	name: string;
	since: Date;
}

/**
 * The wax a chain runs on; `null` where the latest waxing does not name it, or
 * once the chain was lubed after it. `services`: newest first.
 */
export function waxOnChain(
	services: Pick<Service, 'kind' | 'performed_at' | 'product_id'>[],
	names: ProductNames
): WaxOnChain | null {
	const latest = services.find(({ kind }) => kind === 'wax' || kind === 'lube');
	const name = latest?.kind === 'wax' ? names.get(latest.product_id ?? '') : undefined;
	return latest === undefined || name === undefined
		? null
		: { name, since: new Date(latest.performed_at) };
}

/** The waxes to choose from, and the one the chain was waxed with last. */
export interface Waxes {
	catalog: CatalogItem[];
	last: string | null;
}
