import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, expect, test } from 'vitest';
import { appVersion } from './version.ts';

let directory: string;

beforeEach(() => {
	directory = mkdtempSync(join(tmpdir(), 'version-'));
});

afterEach(() => {
	rmSync(directory, { recursive: true });
});

function git(...args: string[]): void {
	const user = ['-c', 'user.name=Test', '-c', 'user.email=test@example.com'];
	const unsigned = ['-c', 'commit.gpgsign=false', '-c', 'tag.gpgsign=false'];
	execFileSync('git', [...user, ...unsigned, ...args], { cwd: directory });
}

test('names the release and the commit', () => {
	git('init', '--quiet');
	git('commit', '--quiet', '--allow-empty', '--message=One');
	expect(appVersion(directory)).toMatch(/^[0-9a-f]{7}$/);

	git('tag', 'v0.2.0');
	expect(appVersion(directory)).toMatch(/^v0\.2\.0 \([0-9a-f]{7}\)$/);

	// The release is older than this commit.
	git('commit', '--quiet', '--allow-empty', '--message=Two');
	expect(appVersion(directory)).toMatch(/^[0-9a-f]{7}$/);
});

test('works without Git', () => {
	expect(appVersion(directory)).toBe('unknown');
});
