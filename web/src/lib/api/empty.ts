import type { components } from './schema.js';

type Schemas = components['schemas'];

const intervals = { interval_distance: null, interval_moving_time: null, interval_days: null };
const details = {
	brand: null,
	model: null,
	purchased_at: null,
	price: null,
	retired_at: null,
	notes: null
};

/** Test data to start from: the fields the API sends as `null` when there is no value. */
export const empty = {
	activity: {
		bike_id: null,
		name: null,
		elevation_gain: null,
		elevation_loss: null,
		start: null,
		external_id: null,
		origin: null,
		device_name: null
	},
	bike: { ...details, bike_type: null },
	catalogItem: { subtype: null, category: null, mpn: null },
	component: { ...details, catalog_item_id: null, subtype: null, mount: null },
	componentType: { measurement: null },
	connection: {
		account_name: null,
		scope: null,
		history_from: null,
		without_gear_bike_id: null,
		synced_at: null,
		sync_error: null
	},
	gear: { name: null, distance: null, bike_id: null, suggested_bike_id: null },
	intervals,
	limit: {
		maker: null,
		source_url: null,
		approved_tool: false,
		speeds: null,
		scope: null,
		set_at: null
	},
	measurement: { service_id: null, tool: null, notes: null },
	option: {
		...intervals,
		maker: null,
		source_url: null,
		product_subtype: null,
		based_on: null,
		scope: null
	},
	rule: { ...intervals, starts_at: null, measured_by: null },
	service: { product_id: null, notes: null },
	status: {
		last_service_id: null,
		remaining_distance: null,
		remaining_moving_time: null,
		noted_dry: null,
		due_by: null
	},
	stravaBike: {
		brand: null,
		model: null,
		strava_gear_id: null,
		first_ride_at: null,
		last_ride_at: null,
		suggested_bike_id: null
	},
	template: { ...intervals, source_url: null, based_on: null, specific: [] }
} satisfies {
	activity: Partial<Schemas['Activity']>;
	bike: Partial<Schemas['Bike']>;
	catalogItem: Partial<Schemas['CatalogItem']>;
	component: Partial<Schemas['Component']>;
	componentType: Partial<Schemas['ComponentTypeEntry']>;
	connection: Partial<Schemas['Connection']>;
	gear: Partial<Schemas['ProviderBike']>;
	intervals: Partial<Schemas['ServiceRule']>;
	limit: Partial<Schemas['LimitOption']>;
	measurement: Partial<Schemas['Measurement']>;
	option: Partial<Schemas['IntervalOption']>;
	rule: Partial<Schemas['ServiceRule']>;
	service: Partial<Schemas['Service']>;
	status: Partial<Schemas['RuleStatus']>;
	stravaBike: Partial<Schemas['StravaBike']>;
	template: Partial<Schemas['RuleTemplate']>;
};
