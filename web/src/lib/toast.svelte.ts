/**
 * One toast at a time at the bottom of the screen, e.g. "Pushed back to
 * Jan 1 · Undo" (docs/design-system.md: an undo toast instead of a
 * confirmation dialog). It outlives navigation, so a sheet can close and
 * the page below shows the toast.
 */
export interface Toast {
	id: number;
	message: string;
	/** An action such as Undo; the toast closes when it is pressed. */
	action?: { label: string; run: () => Promise<void> | void };
}

/** How long a toast stays, long enough to reach Undo. */
const visibleFor = 6000;

let nextId = 1;
let timer: ReturnType<typeof setTimeout> | undefined;

export const toasts = $state<{ current: Toast | null }>({ current: null });

export function showToast(message: string, action?: Toast['action']): void {
	clearTimeout(timer);
	const toast = { id: nextId++, message, action };
	toasts.current = toast;
	timer = setTimeout(() => {
		dismissToast(toast.id);
	}, visibleFor);
}

export function dismissToast(id: number): void {
	if (toasts.current?.id === id) {
		toasts.current = null;
	}
}
