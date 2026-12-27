import type { components } from '#lib/api/schema.js';
import type { Problem } from '#lib/api/problem.js';
import type { BikeType } from '#lib/bikes/bike-type.js';
import { formatShortDate } from '#lib/shared/format.js';
import { mapping, type Choice } from './import.js';

type BikeMapping = components['schemas']['BikeMapping'];
type Connection = components['schemas']['Connection'];

/** "just now", "12 min ago", "3 h ago", then the day. */
export function formatAgo(date: Date, now: Date = new Date()): string {
	const minutes = Math.floor((now.getTime() - date.getTime()) / 60_000);
	if (minutes < 1) {
		return 'just now';
	}
	if (minutes < 60) {
		return `${String(minutes)} min ago`;
	}
	const hours = Math.floor(minutes / 60);
	return hours < 24 ? `${String(hours)} h ago` : formatShortDate(date, now);
}

/** Whether syncing stopped until the user links the account again. */
export function isRevoked(connection: Connection): boolean {
	return connection.sync_error !== null && connection.sync_error !== undefined;
}

/** How the connection is doing, for the line below "Intervals.icu". */
export function statusLine(connection: Connection, now: Date = new Date()): string {
	if (isRevoked(connection)) {
		return 'Access ended, connect again';
	}
	if (connection.status === 'setup') {
		return 'Connected, choose your bikes';
	}
	return connection.synced_at === null || connection.synced_at === undefined
		? 'Connected, first sync is running'
		: `Synced ${formatAgo(new Date(connection.synced_at), now)}`;
}

/**
 * Where the rides of each bike at Intervals.icu go, as the selects show it.
 * Before the setup that is a guess: the bike it had before or one of the
 * same name, else a new one. Later it is what was chosen.
 */
export function gearChoices(connection: Connection): Record<string, Choice> {
	const choices: Record<string, Choice> = {};
	for (const gear of connection.gear) {
		const setup = connection.status === 'setup';
		const bike = gear.bike_id ?? (setup ? gear.suggested_bike_id : null);
		if (bike !== null && bike !== undefined) {
			choices[gear.key] = `bike:${bike}`;
		} else if (setup) {
			choices[gear.key] = gear.retired ? 'create_retired' : 'create';
		} else {
			choices[gear.key] = 'unassigned';
		}
	}
	return choices;
}

/** The `bikes` of the setup request. */
export function gearMappings(
	gear: Connection['gear'],
	choices: Record<string, Choice>,
	types: Record<string, BikeType | undefined>
): BikeMapping[] {
	return gear.map(({ key }) => mapping(key, choices[key] ?? 'unassigned', types[key]));
}

const linkErrors: Record<string, string> = {
	account_already_linked: 'This Intervals.icu account is already connected to another user here.',
	api_key_not_allowed: 'This server does not take API keys.',
	integrations_not_configured: 'This server is not set up for Intervals.icu.',
	invalid_state: 'That took too long or was started elsewhere. Please connect again.',
	oauth_not_configured: 'This server is not set up for Intervals.icu.',
	provider_unavailable: 'Intervals.icu does not answer right now. Try again in a few minutes.'
};

/** Why linking failed, in words. */
export function linkError(problem: Problem, method: 'oauth' | 'api_key'): string {
	if (problem.code === 'provider_rejected') {
		return method === 'api_key'
			? 'Intervals.icu does not know this API key. Check that you copied all of it.'
			: 'Intervals.icu did not confirm the access. Please connect again.';
	}
	return linkErrors[problem.code ?? ''] ?? problem.detail ?? problem.title;
}
