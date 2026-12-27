import { describe, expect, it } from 'vitest';
import { webInbox } from './mail.js';
import { readPendingLogin, savePendingLogin } from './pending.js';

function memoryStorage(): Pick<Storage, 'getItem' | 'setItem'> {
	const items = new Map<string, string>();
	return {
		getItem: (key) => items.get(key) ?? null,
		setItem: (key, value) => {
			items.set(key, value);
		}
	};
}

describe('pending login', () => {
	it('round-trips through storage', () => {
		const storage = memoryStorage();
		const pending = {
			loginCodeId: '0193f1c2-0000-7000-8000-000000000000',
			email: 'rider@example.com',
			expiresAt: '2026-12-19T00:10:00Z',
			sentAt: 1_797_638_000_000
		};
		savePendingLogin(storage, pending);
		expect(readPendingLogin(storage)).toEqual(pending);
	});

	it('ignores missing or broken entries', () => {
		expect(readPendingLogin({ getItem: () => null })).toBeNull();
		expect(readPendingLogin({ getItem: () => '{nope' })).toBeNull();
		expect(readPendingLogin({ getItem: () => '{"email":"a@b.c"}' })).toBeNull();
	});
});

describe('webInbox', () => {
	it('knows common providers, case-insensitively', () => {
		expect(webInbox('Rider@GMail.com')).toBe('https://mail.google.com/mail/u/0/#inbox');
		expect(webInbox('rider@posteo.de')).toBe('https://posteo.de/webmail/');
	});

	it('returns nothing for other domains', () => {
		expect(webInbox('rider@example.com')).toBeNull();
	});
});
