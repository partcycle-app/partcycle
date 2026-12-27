/**
 * One toast at a time at the bottom of the screen, e.g. "Pushed back to
 * Jan 1 · Undo" (docs/design-system.md: an undo toast instead of a
 * confirmation dialog). It outlives navigation, so a sheet can close and
 * the page below shows the toast.
 *
 * Where the API has no way back (deleting a ride, resolving a conflict),
 * the toast carries the step as `commit` instead: it runs once the toast
 * is gone without Undo (timed out, replaced by the next toast, or the page
 * is left), and Undo simply drops it.
 */
export interface Toast {
	id: number;
	message: string;
	/** An action such as Undo; the toast closes when it is pressed. */
	action?: { label: string; run: () => Promise<void> | void };
	/** The step to take unless the action is pressed first. */
	commit?: () => Promise<void> | void;
}

/** How long a toast stays, long enough to reach Undo. */
const visibleFor = 6000;

let nextId = 1;
let timer: ReturnType<typeof setTimeout> | undefined;

export const toasts = $state<{ current: Toast | null }>({ current: null });

/** Steps on their way to the server. */
let running: Promise<unknown> = Promise.resolve();

/** Runs the pending step of the current toast, if any, and forgets it. */
export function flushToast(): void {
	const commit = toasts.current?.commit;
	if (toasts.current === null || commit === undefined) {
		return;
	}
	toasts.current.commit = undefined;
	running = Promise.allSettled([running, commit()]);
}

/**
 * Closes the toast and waits until its step and those before it are through,
 * for what makes them impossible, such as signing out.
 */
export async function settleToasts(): Promise<void> {
	if (toasts.current !== null) {
		dismissToast(toasts.current.id);
	}
	await running;
}

export function showToast(
	message: string,
	action?: Toast['action'],
	commit?: Toast['commit']
): void {
	clearTimeout(timer);
	flushToast();
	const toast = { id: nextId++, message, action, commit };
	toasts.current = toast;
	timer = setTimeout(() => {
		dismissToast(toast.id);
	}, visibleFor);
}

/** Closes the toast; its pending step runs. */
export function dismissToast(id: number): void {
	if (toasts.current?.id === id) {
		flushToast();
		toasts.current = null;
	}
}

/** Undo: closes the toast and drops its pending step. */
export function cancelToast(id: number): void {
	if (toasts.current?.id === id) {
		toasts.current.commit = undefined;
		toasts.current = null;
	}
}
