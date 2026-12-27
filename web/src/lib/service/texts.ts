import type { components } from '#lib/api/schema.js';
import { formatDays, formatDistance, formatHours, type UnitSystem } from '#lib/shared/format.js';
import type { ProductNames } from './products.js';
import { ruleAction } from './status.js';

type Measurement = components['schemas']['Measurement'];
type MeasurementKind = components['schemas']['MeasurementKind'];
type RuleTemplate = components['schemas']['RuleTemplate'];
type Service = components['schemas']['Service'];
type ServiceKind = components['schemas']['ServiceKind'];
type ServiceRule = components['schemas']['ServiceRule'];

/** "500 km", "400 km or 3 months"; empty for a rule without intervals. */
export function ruleInterval(
	rule: Pick<ServiceRule, 'interval_distance' | 'interval_moving_time' | 'interval_days'>,
	units: UnitSystem
): string {
	const every: string[] = [];
	if (rule.interval_distance !== null && rule.interval_distance !== undefined) {
		every.push(formatDistance(rule.interval_distance, units));
	}
	if (rule.interval_moving_time !== null && rule.interval_moving_time !== undefined) {
		every.push(formatHours(rule.interval_moving_time));
	}
	if (rule.interval_days !== null && rule.interval_days !== undefined) {
		every.push(formatDays(rule.interval_days));
	}
	return every.join(' or ');
}

/** "Wax every 500 km", "Top up sealant every 400 km or 3 months". */
export function ruleTitle(rule: ServiceRule, units: UnitSystem): string {
	const action = ruleAction(rule.kind);
	const interval = ruleInterval(rule, units);
	return interval === '' ? action : `${action} every ${interval}`;
}

export const measurementLabels: Record<MeasurementKind, string> = {
	chain_elongation: 'Elongation',
	tread_depth: 'Tread depth',
	pad_thickness: 'Pad thickness',
	rotor_thickness: 'Rotor thickness'
};

const measurementUnits: Record<MeasurementKind, string> = {
	chain_elongation: '%',
	tread_depth: 'mm',
	pad_thickness: 'mm',
	rotor_thickness: 'mm'
};

const twoDecimals = new Intl.NumberFormat('en-US', {
	minimumFractionDigits: 2,
	maximumFractionDigits: 2
});
const oneDecimal = new Intl.NumberFormat('en-US', { maximumFractionDigits: 1 });

/** "0.25 %", "1.5 mm". */
export function formatMeasurement(kind: MeasurementKind, value: number): string {
	const unit = measurementUnits[kind];
	return `${unit === '%' ? twoDecimals.format(value) : oneDecimal.format(value)} ${unit}`;
}

/** What a finished service is called: "Waxed". */
export const pastTense: Record<ServiceKind, string> = {
	wax: 'Waxed',
	lube: 'Lubed',
	clean: 'Cleaned',
	sealant_refresh: 'Topped up sealant',
	brake_bleed: 'Bled',
	replace: 'Replaced',
	truing: 'Trued',
	pad_check: 'Checked pads',
	check: 'Checked',
	hub_service: 'Serviced hub',
	freehub_service: 'Serviced freehub',
	overhaul: 'Overhauled',
	lower_leg_service: 'Serviced lower legs',
	air_can_service: 'Serviced air can',
	damper_service: 'Full service done'
};

/** "Waxed", "Topped up sealant". */
export function serviceText(
	kind: ServiceKind,
	measurements: Pick<Measurement, 'kind' | 'value'>[]
): string {
	const done = pastTense[kind];
	if (measurements.length === 0) {
		return done;
	}
	const measured = measurements.map((m) => formatMeasurement(m.kind, m.value)).join(', ');
	return `${done}, measured ${measured}`;
}

/** A service as its form edits it. */
export interface LoggedService {
	id: string;
	kind: ServiceKind;
	at: Date;
	/** "Waxed, measured 0.25 %" */
	text: string;
	/** What it was done with, "Silca Secret Chain Blend"; `null` if not known. */
	product: string | null;
	/** The catalog entry of that. */
	productId: string | null;
	/** Empty without one. */
	note: string;
}

export function loggedService(service: Service, products: ProductNames): LoggedService {
	return {
		id: service.id,
		kind: service.kind,
		at: new Date(service.performed_at),
		text: serviceText(service.kind, service.measurements),
		product: products.get(service.product_id ?? '') ?? null,
		productId: service.product_id ?? null,
		note: service.notes ?? ''
	};
}

/** "every 400 km", "every 50 h", "every 1 year" */
export function templateInterval(template: RuleTemplate, units: UnitSystem): string {
	const every: string[] = [];
	if (template.interval_distance !== null && template.interval_distance !== undefined) {
		every.push(formatDistance(template.interval_distance, units));
	}
	if (template.interval_moving_time !== null && template.interval_moving_time !== undefined) {
		every.push(formatHours(template.interval_moving_time));
	}
	if (template.interval_days !== null && template.interval_days !== undefined) {
		every.push(formatDays(template.interval_days));
	}
	return every.length === 0 ? '' : `every ${every.join(' or ')}`;
}
