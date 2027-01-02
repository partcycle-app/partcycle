/**
 * What went wrong, in words the rider can act on. The API only sends a stable
 * `code` and the name of the HTTP status ("Unprocessable Entity").
 *
 * Only codes that the app can run into. Where a screen knows more than the
 * code says, it brings its own sentence.
 */
const byCode: Record<string, string> = {
	// Mounting, unmounting and swapping parts.
	already_mounted: 'The part is mounted already. Reload the page to see where.',
	already_retired: 'The bike is retired already. Reload the page.',
	component_retired: 'The part or the bike was retired before that date.',
	has_parts: 'The bike has parts already. Reload the page.',
	invalid_interval: 'The part was mounted after that date. Pick a later one.',
	invalid_slot: 'The part does not fit there.',
	mount_overlap: 'The part was mounted somewhere else at that time. Pick a later date.',
	not_retired: 'The bike is in use already. Reload the page.',
	not_mounted: 'The part is not mounted any more. Reload the page.',
	slot_occupied: 'Another part was mounted there at that time. Pick a later date.',
	slot_type_mismatch: 'The part does not fit there.',
	type_mismatch: 'The new part is of another type than the old one.',

	// Services, measurements and reminders.
	already_noted: 'You noted this already. Reload the page.',
	deferral_limit: 'This cannot wait any longer. Log the service instead.',
	intervals_not_own: 'Only your own interval can be changed.',
	invalid_limit: 'That limit cannot be right. Check the number.',
	invalid_value: 'That value cannot be right. Check the number.',
	kind_not_allowed: 'This service does not fit the part.',
	noted_dry: 'You noted that the chain sounds dry. Log the wax instead.',
	measure_instead: 'This depends on the wear. Measure the part instead.',
	rule_exists: 'The part has this reminder already.',
	rule_not_started: 'This reminder has not started yet.',
	source_without_interval: 'There is no interval from this source any more. Reload the page.',
	source_without_limit: 'There is no limit from this source any more. Reload the page.',
	already_resurfaced: 'This reminder is back already.',

	// Rides and imports.
	activity_overlap: 'Another ride was recorded at the same time.',
	duplicate_activity: 'This ride is here already.',
	import_not_ready: 'This import is not open any more. Reload the page.',
	setup_required: 'Finish the setup of Intervals.icu first.',

	// Fields.
	invalid_brand: 'The brand is too long.',
	invalid_initial_distance: 'That distance is too long.',
	invalid_model: 'The model is too long.',
	invalid_name: 'The name is empty or too long.',
	invalid_notes: 'The note is too long.'
};

/** The sentence for a failed request; every status has one. */
export function problemText(status: number, code?: string): string {
	const known = code === undefined ? undefined : byCode[code];
	if (known !== undefined) {
		return known;
	}
	switch (status) {
		case 401:
			return 'You are signed out. Sign in and try again.';
		case 404:
			return 'This is not here any more. Reload the page.';
		case 409:
			return 'Something changed in the meantime. Reload the page and try again.';
		case 413:
			return 'That is too large.';
		case 429:
			return 'Too many tries. Wait a moment and try again.';
		default:
			return status >= 400 && status < 500
				? 'That did not work. Check what you entered and try again.'
				: 'Something went wrong on our side. Try again in a moment.';
	}
}
