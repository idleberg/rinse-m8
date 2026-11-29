// `tauri build` refuses to run when an npm package and its crate differ in
// major.minor. Checking at commit time catches a one-sided update before it
// reaches the release workflow.
import { file, Glob } from 'bun';

const lock = await file('src-tauri/Cargo.lock').text();
const crates = new Map(
	[...lock.matchAll(/^name = "(.+)"\nversion = "(.+)"$/gmu)].map(([, name, version]) => [
		name,
		version,
	]),
);
const minor = (version: string) => version.split('.').slice(0, 2).join('.');

const paths = await Array.fromAsync(
	new Glob('{api,plugin-*}/package.json').scan({
		cwd: 'node_modules/@tauri-apps',
		followSymlinks: true,
	}),
);
const packages = await Promise.all(
	paths.map((path) => file(`node_modules/@tauri-apps/${path}`).json()),
);

const mismatches = packages.flatMap(({ name, version }) => {
	const crate = name === '@tauri-apps/api' ? 'tauri' : name.replace('@tauri-apps/', 'tauri-');
	const crateVersion = crates.get(crate);

	return crateVersion && minor(version) !== minor(crateVersion)
		? [`${crate} (v${crateVersion}) : ${name} (v${version})`]
		: [];
});

if (mismatches.length > 0) {
	throw new Error(`Tauri npm packages and crates differ in major.minor:\n${mismatches.join('\n')}`);
}
