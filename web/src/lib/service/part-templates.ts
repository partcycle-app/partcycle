import type { components } from '#lib/api/schema.js';
import type { Reminder } from './reminder.js';

type CatalogItem = components['schemas']['CatalogItem'];
type ComponentType = components['schemas']['ComponentType'];
type RuleTemplate = components['schemas']['RuleTemplate'];

/**
 * Whether what was typed as brand and model starts with `brand`, whatever the
 * case, gaps and hyphens. The API does the same (`catalog_brand_of`).
 */
export function startsWithBrand(typed: string, brand: string): boolean {
	const letters = brand.toLowerCase().match(/[\p{L}\p{N}]/gu) ?? [];
	const pattern = `^[^\\p{L}\\p{N}]*${letters.join('[^\\p{L}\\p{N}]*')}(?![\\p{L}\\p{N}])`;
	return letters.length > 0 && new RegExp(pattern, 'u').test(typed.toLowerCase());
}

/**
 * The templates for a part still to be added, with the intervals for its
 * model, else its brand, else the general ones.
 */
export function templatesFor(
	templates: RuleTemplate[],
	type: ComponentType,
	/** The catalog entry it is, if any. */
	item: Pick<CatalogItem, 'id' | 'brand' | 'generic'> | null,
	/** Brand and model in the user's words. */
	typed: string
): RuleTemplate[] {
	const ofBrand = (brand: string): boolean =>
		item === null || item.generic ? startsWithBrand(typed, brand) : item.brand === brand;
	return templates
		.filter((template) => template.component_type === type)
		.map((template) => {
			const found =
				template.specific.find(({ catalog_item_id: id }) => id !== null && id === item?.id) ??
				template.specific.find(({ catalog_item_id: id, brand }) => id === null && ofBrand(brand));
			const start = found?.options.find(({ source }) => source === found.interval_source);
			return found === undefined || start === undefined
				? template
				: {
						...template,
						interval_source: found.interval_source,
						interval_distance: start.interval_distance,
						interval_moving_time: start.interval_moving_time,
						interval_days: start.interval_days,
						source_url: start.source_url,
						based_on: start.based_on,
						options: found.options
					};
		});
}

/** The reminder after the brand or model changed: a source that has no interval any more gives way to the usual one. */
export function keepOffered(reminder: Reminder, templates: RuleTemplate[]): Reminder {
	const template = templates.find(({ kind }) => kind === reminder.kind);
	return reminder.source === 'own' ||
		template === undefined ||
		template.options.some(({ source }) => source === reminder.source)
		? reminder
		: { ...reminder, source: template.interval_source };
}
