/**
 * Web mail inboxes for common providers. A web page cannot open the device's
 * mail app at its inbox (`mailto:` only starts a new message), so the code
 * screen links the provider's web inbox where we know it, and shows nothing
 * otherwise.
 */
const inboxes: Record<string, string> = {
	'gmail.com': 'https://mail.google.com/mail/u/0/#inbox',
	'googlemail.com': 'https://mail.google.com/mail/u/0/#inbox',
	'outlook.com': 'https://outlook.live.com/mail/',
	'hotmail.com': 'https://outlook.live.com/mail/',
	'live.com': 'https://outlook.live.com/mail/',
	'icloud.com': 'https://www.icloud.com/mail/',
	'me.com': 'https://www.icloud.com/mail/',
	'proton.me': 'https://mail.proton.me/',
	'protonmail.com': 'https://mail.proton.me/',
	'pm.me': 'https://mail.proton.me/',
	'gmx.de': 'https://www.gmx.net/',
	'gmx.net': 'https://www.gmx.net/',
	'web.de': 'https://web.de/',
	'posteo.de': 'https://posteo.de/webmail/',
	'mailbox.org': 'https://login.mailbox.org/',
	'yahoo.com': 'https://mail.yahoo.com/',
	'fastmail.com': 'https://app.fastmail.com/'
};

export function webInbox(email: string): string | null {
	const domain = email.slice(email.lastIndexOf('@') + 1).toLowerCase();
	return inboxes[domain] ?? null;
}
