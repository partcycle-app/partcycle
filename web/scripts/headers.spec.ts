import { describe, expect, it } from 'vitest';
import { headersFile } from './headers';

describe('headersFile', () => {
	const html = '<script>alert(1)</script><script type="module" src="/a.js"></script>';

	it('allows the inline scripts of the page and no others', () => {
		expect(headersFile(html, '')).toContain(
			"script-src 'self' 'wasm-unsafe-eval' 'sha256-bhHHL3z2vDgxUt0W3dWQOrprscmda2Y5pLsLg4GF+pI=';"
		);
	});

	it('allows requests to an API with an address of its own', () => {
		expect(headersFile(html, '')).toContain("connect-src 'self';");
		expect(headersFile(html, 'https://api.example.com/')).toContain(
			"connect-src 'self' https://api.example.com;"
		);
	});
});
