/** Whether a key press belongs to what has the focus: a field, a menu, a dialog. */
export function isTaken(event: KeyboardEvent): boolean {
	if (event.defaultPrevented || event.isComposing) {
		return true;
	}
	const target = event.target;
	return (
		target instanceof Element &&
		target.closest('input, textarea, select, dialog, [role=menu], [role=radiogroup]') !== null
	);
}

export function hasModifier(event: KeyboardEvent): boolean {
	return event.metaKey || event.ctrlKey || event.altKey;
}
