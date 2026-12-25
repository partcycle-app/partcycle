/** Room above and below the thumb, px. */
const inset = 4;
/** Long content must still leave something to grab, px. */
const minThumb = 36;

export interface Measure {
	/** Visible height of the scroll area. */
	view: number;
	/** Height of everything in it. */
	content: number;
	/** How far it is scrolled. */
	top: number;
}

export interface Thumb {
	size: number;
	offset: number;
}

function track({ view, content }: Measure): { size: number; room: number } {
	const length = view - 2 * inset;
	const size = Math.min(length, Math.max(minThumb, (length * view) / content));
	return { size, room: length - size };
}

/** Where the thumb sits; `null` when there is nothing to scroll. */
export function thumbOf(area: Measure): Thumb | null {
	// Zoomed pages round to a stray pixel.
	const range = area.content - area.view;
	if (range <= 1 || area.view <= 2 * inset) {
		return null;
	}
	const { size, room } = track(area);
	const share = Math.min(Math.max(area.top / range, 0), 1);
	return { size, offset: inset + share * room };
}

/** How far to scroll so that the thumb starts at `offset`. */
export function scrollTopAt(offset: number, area: Measure): number {
	const { room } = track(area);
	if (room <= 0) {
		return 0;
	}
	const share = Math.min(Math.max((offset - inset) / room, 0), 1);
	return share * (area.content - area.view);
}
