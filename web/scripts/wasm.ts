// Builds the Rust crate server/crates/import-wasm for the browser, into
// src/lib/imports/wasm/: `pnpm wasm`, also part of `pnpm dev` and
// `pnpm build`. Needs rustup; everything else is installed here.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';

const web = path.resolve(import.meta.dirname, '..');
const server = path.resolve(web, '../server');
const target = 'wasm32-unknown-unknown';

// In server/, so that rust-toolchain.toml picks the toolchain.
const run = (command: string, ...args: string[]): void => {
	execFileSync(command, args, { cwd: server, stdio: 'inherit' });
};

/** The version of a crate the server's Cargo.lock has settled on. */
function locked(crate: string): string {
	const lock = readFileSync(path.join(server, 'Cargo.lock'), 'utf8');
	const version = new RegExp(`name = "${crate}"\\r?\\nversion = "([^"]+)"`).exec(lock)?.[1];
	if (version === undefined) {
		throw new Error(`${crate} is not in server/Cargo.lock`);
	}
	return version;
}

// The tool only works with the very version of the crate.
const version = locked('wasm-bindgen');
const tools = path.join(web, '.wasm-bindgen', version);
if (!existsSync(path.join(tools, 'bin'))) {
	run('cargo', 'install', '--locked', `wasm-bindgen-cli@${version}`, '--root', tools);
}

run('rustup', 'target', 'add', target);
run('cargo', 'build', '--locked', '--release', '--target', target, '-p', 'import-wasm');
run(
	path.join(tools, 'bin/wasm-bindgen'),
	path.join(server, `target/${target}/release/import_wasm.wasm`),
	...['--target', 'web', '--out-dir', path.join(web, 'src/lib/imports/wasm')],
	...['--remove-name-section', '--remove-producers-section']
);
