import type { components } from '#lib/api/schema.js';
import { loadLubricants, loadSealants } from '#lib/shared/data.js';

type CatalogItem = components['schemas']['CatalogItem'];
type Service = components['schemas']['Service'];
type ServiceKind = components['schemas']['ServiceKind'];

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

/** The services that name what they were done with. */
export type ProductKind = 'wax' | 'sealant_refresh';

/** The products of the catalog for a kind of service. */
export function loadProducts(
	fetch: typeof globalThis.fetch,
	kind: ProductKind
): Promise<CatalogItem[]> {
	return kind === 'wax' ? loadLubricants(fetch) : loadSealants(fetch);
}

export async function loadProductNames(fetch: typeof globalThis.fetch): Promise<ProductNames> {
	const items = (await Promise.all([loadLubricants(fetch), loadSealants(fetch)])).flat();
	return new Map(items.map((item) => [item.id, productName(item)]));
}

export interface ProductInUse {
	name: string;
	since: Date;
}

/** What is on or in a part now, by the service that put it there. */
export type ProductsInUse = Partial<Record<ServiceKind, ProductInUse>>;

/** The services that end what the kind before them put on. */
const endedBy: Record<ProductKind, ServiceKind[]> = {
	wax: ['wax', 'lube'],
	sealant_refresh: ['sealant_refresh']
};

/**
 * The wax a chain runs on, the sealant in a tire. Nothing where the latest
 * service does not name it, or once a waxed chain was lubed. `services`:
 * newest first.
 */
export function productsInUse(
	services: Pick<Service, 'kind' | 'performed_at' | 'product_id'>[],
	names: ProductNames
): ProductsInUse {
	const found: ProductsInUse = {};
	for (const kind of ['wax', 'sealant_refresh'] as const) {
		const latest = services.find((service) => endedBy[kind].includes(service.kind));
		const name = latest?.kind === kind ? names.get(latest.product_id ?? '') : undefined;
		if (latest !== undefined && name !== undefined) {
			found[kind] = { name, since: new Date(latest.performed_at) };
		}
	}
	return found;
}

/** The products to choose from for a kind of service, and the one used last. */
export interface ProductChoice {
	kind: ProductKind;
	catalog: CatalogItem[];
	last: string | null;
	/** What a chain runs on until it is waxed now; `null` if it was never waxed, or lubed since. */
	waxed: Waxing | null;
}

/** The waxing before the one that is logged. */
export interface Waxing {
	at: Date;
	/** "Silca Secret Chain Blend"; `null` if not known. */
	name: string | null;
}

/** `services`: newest first. */
export function lastWaxing(
	services: Pick<Service, 'kind' | 'performed_at' | 'product_id'>[],
	catalog: Pick<CatalogItem, 'id' | 'brand' | 'model' | 'generic'>[]
): Waxing | null {
	const latest = services.find((service) => endedBy.wax.includes(service.kind));
	if (latest?.kind !== 'wax') {
		return null;
	}
	const item = catalog.find(({ id }) => id === latest.product_id);
	return {
		at: new Date(latest.performed_at),
		name: item === undefined ? null : productName(item)
	};
}
