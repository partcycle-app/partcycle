/**
 * The login code waiting to be entered, kept in sessionStorage so the code
 * screen survives a reload and "Change email" can prefill the address.
 */
export interface PendingLogin {
	loginCodeId: string;
	email: string;
	/** ISO timestamp from the API. */
	expiresAt: string;
	/** When the code was sent (ms since epoch), for the resend countdown. */
	sentAt: number;
}

const key = 'pending-login';

export function savePendingLogin(storage: Pick<Storage, 'setItem'>, pending: PendingLogin): void {
	storage.setItem(key, JSON.stringify(pending));
}

export function readPendingLogin(storage: Pick<Storage, 'getItem'>): PendingLogin | null {
	const raw = storage.getItem(key);
	if (raw === null) {
		return null;
	}
	try {
		const value = JSON.parse(raw) as Partial<PendingLogin>;
		if (
			typeof value.loginCodeId === 'string' &&
			typeof value.email === 'string' &&
			typeof value.expiresAt === 'string' &&
			typeof value.sentAt === 'number'
		) {
			return {
				loginCodeId: value.loginCodeId,
				email: value.email,
				expiresAt: value.expiresAt,
				sentAt: value.sentAt
			};
		}
	} catch {
		// Fall through: anything unreadable counts as no pending login.
	}
	return null;
}

export function clearPendingLogin(storage: Pick<Storage, 'removeItem'>): void {
	storage.removeItem(key);
}
