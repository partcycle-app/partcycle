// The version shown in the settings, read from Git when the app is built.
import { spawnSync } from 'node:child_process';

/**
 * The checked out release and commit, e.g. "v0.2.0 (abc1234)"; only the commit
 * between releases, and "unknown" without Git, e.g. in a downloaded archive.
 */
export function appVersion(directory: string): string {
	const git = (...args: string[]): string => {
		const { status, stdout } = spawnSync('git', args, { cwd: directory, encoding: 'utf8' });
		return status === 0 ? stdout.trim() : '';
	};
	const commit = git('rev-parse', '--short=7', 'HEAD');
	if (commit === '') {
		return 'unknown';
	}
	const release = git('describe', '--tags', '--exact-match', '--match=v*', 'HEAD');
	return release === '' ? commit : `${release} (${commit})`;
}
