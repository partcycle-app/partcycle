import type { components } from '#lib/api/schema.js';
import { subtypeLabel } from '#lib/shared/subtypes.js';
import { makeOf } from './part-name.js';

type CatalogItem = components['schemas']['CatalogItem'];
type BikeType = components['schemas']['BikeType'];
type Category = components['schemas']['CatalogCategory'];
type ComponentType = components['schemas']['ComponentType'];
type NewComponent = components['schemas']['CreateComponent'];

/** Brand and model as they stand in their fields, empty where not known. */
export interface Make {
	brand: string;
	model: string;
}

/** "KMC X12"; a generic entry goes by its model alone. */
export function itemName(item: Pick<CatalogItem, 'brand' | 'model' | 'generic'>): string {
	return item.generic ? item.model : `${item.brand} ${item.model}`;
}

const categoryLabels: Record<Category, string> = { road: 'Road', gravel: 'Gravel', mtb: 'MTB' };

const categoryOf: Record<BikeType, Category> = {
	road: 'road',
	gravel: 'gravel',
	hardtail: 'mtb',
	full_suspension: 'mtb'
};

/** What the fields say once `item` is picked. */
export function makeOfItem(item: Pick<CatalogItem, 'brand' | 'model' | 'generic'>): Make {
	return { brand: item.generic ? '' : item.brand, model: item.model };
}

/** "DT Swiss", "DTSwiss" and "dt-swiss" are the same brand, as for the API. */
const letters = (brand: string): string => brand.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '');

const words = (query: string): string[] => query.toLowerCase().split(/\s+/).filter(Boolean);

function hasWords(text: string, query: string): boolean {
	const name = text.toLowerCase();
	return words(query).every((word) => name.includes(word));
}

/** The brands the catalog has parts of `type` from. */
function brandsOf(items: CatalogItem[], type: ComponentType): string[] {
	const brands = items.filter((i) => i.type === type && !i.generic).map((i) => i.brand);
	return [...new Set(brands)].sort((a, b) => a.localeCompare(b, 'en'));
}

/** The brand as the catalog spells it, `null` for one it does not have. */
function knownBrand(items: CatalogItem[], type: ComponentType, typed: string): string | null {
	const wanted = letters(typed);
	return brandsOf(items, type).find((brand) => letters(brand) === wanted) ?? null;
}

/** The catalog entry that was typed or picked, whatever its case and in whichever field. */
export function findItem(
	items: CatalogItem[],
	type: ComponentType,
	{ brand, model }: Make
): CatalogItem | null {
	const wanted = makeOf({
		brand: knownBrand(items, type, brand) ?? brand.trim(),
		model: model.trim()
	}).toLowerCase();
	return (
		items.find((item) => item.type === type && itemName(item).toLowerCase() === wanted) ?? null
	);
}

/** What is saved of brand and model, spelled as in the catalog where it knows them. */
export function makeFields(
	items: CatalogItem[],
	type: ComponentType,
	make: Make
): Required<Pick<NewComponent, 'brand' | 'model' | 'catalog_item_id'>> {
	const item = findItem(items, type, make);
	const { brand, model } =
		item === null
			? {
					brand: knownBrand(items, type, make.brand) ?? make.brand.trim(),
					model: make.model.trim()
				}
			: makeOfItem(item);
	return {
		brand: brand === '' ? null : brand,
		model: model === '' ? null : model,
		catalog_item_id: item?.id ?? null
	};
}

function noteOf({ type, model, category, subtype }: CatalogItem): string | undefined {
	if (type === 'pads' && subtype !== null) {
		const compound = subtypeLabel(subtype);
		// Some makers have it in the name.
		return hasWords(model, compound) ? undefined : compound;
	}
	if (category === null) {
		return undefined;
	}
	const label = categoryLabels[category];
	return subtype === 'tubeless' ? `${label}, tubeless` : label;
}

/** The brands with every word of `query`. */
export function suggestBrands(items: CatalogItem[], type: ComponentType, query: string): string[] {
	return brandsOf(items, type).filter((brand) => hasWords(brand, query));
}

/**
 * The models of `brand` with every word of `query`. Without a brand those of
 * all brands, named in full, generic ones first. Then come those for the
 * riding of `bikeType`. The note says what a model is for, whether a tire can be ridden
 * without a tube and what brake pads are made of; its words count, too.
 */
export function suggestModels(
	items: CatalogItem[],
	type: ComponentType,
	brand: string,
	query: string,
	bikeType: BikeType | null = null
): { id: string; label: string; note: string | undefined }[] {
	const wanted = bikeType === null ? null : categoryOf[bikeType];
	const any = brand.trim() === '';
	const known = any ? null : knownBrand(items, type, brand);
	return (
		items
			.filter((item) => item.type === type && (any || (!item.generic && item.brand === known)))
			.map((item) => ({
				id: item.id,
				label: any ? itemName(item) : item.model,
				note: noteOf(item),
				first: Number(item.generic) * 2 + Number(wanted !== null && item.category === wanted)
			}))
			.filter(({ label, note = '' }) => hasWords(`${label} ${note}`, query))
			// "9-speed" before "10-speed".
			.sort((a, b) => b.first - a.first || a.label.localeCompare(b.label, 'en', { numeric: true }))
			.map(({ id, label, note }) => ({ id, label, note }))
	);
}

/** The fields after `brand` was picked: a model that only others make goes. */
export function withBrand(
	items: CatalogItem[],
	type: ComponentType,
	model: string,
	brand: string
): Make {
	const wanted = model.trim().toLowerCase();
	const makers = items
		.filter((item) => item.type === type && item.model.toLowerCase() === wanted)
		.map((item) => item.brand);
	return { brand, model: makers.length === 0 || makers.includes(brand) ? model : '' };
}
