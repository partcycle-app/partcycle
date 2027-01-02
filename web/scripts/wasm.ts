// Builds the Rust crate in wasm/ for the browser, into
// src/lib/imports/wasm/: `pnpm wasm`, also part of `pnpm dev` and
// `pnpm build`. Needs rustup; everything else is installed here.
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';

const web = path.resolve(import.meta.dirname, '..');
const crate = path.join(web, 'wasm');
const target = 'wasm32-unknown-unknown';

// In wasm/, so that rust-toolchain.toml picks the toolchain.
const run = (command: string, ...args: string[]): void => {
	execFileSync(command, args, { cwd: crate, stdio: 'inherit' });
};

/** The version of a dependency that Cargo.lock has settled on. */
function locked(name: string): string {
	const lock = readFileSync(path.join(crate, 'Cargo.lock'), 'utf8');
	const version = new RegExp(`name = "${name}"\\r?\\nversion = "([^"]+)"`).exec(lock)?.[1];
	if (version === undefined) {
		throw new Error(`${name} is not in wasm/Cargo.lock`);
	}
	return version;
}

// The tool only works with the very version of the crate.
const version = locked('wasm-bindgen');
const tools = path.join(web, '.wasm-bindgen', version);
if (!existsSync(path.join(tools, 'bin'))) {
	run('cargo', 'install', '--locked', `wasm-bindgen-cli@${version}`, '--root', tools);
}

run('cargo', 'build', '--locked', '--release', '--target', target);
run(
	path.join(tools, 'bin/wasm-bindgen'),
	path.join(crate, `target/${target}/release/import_wasm.wasm`),
	...['--target', 'web', '--out-dir', path.join(web, 'src/lib/imports/wasm')],
	...['--remove-name-section', '--remove-producers-section']
);
