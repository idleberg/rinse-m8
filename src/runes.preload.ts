import { file, plugin, Transpiler } from 'bun';
import { compileModule } from 'svelte/compiler';

// With a query, as a test file may import a copy of its own
const runeModule = /\.svelte\.ts(?:\?.*)?$/u;
const query = /\?.*$/u;
const nucleoModule = /nucleo-matcher-wasm\/dist\/nucleo_wasm\.mjs$/u;

// Bun can't run runes as written, so `bun test` compiles `.svelte.ts` modules the way Vite does
plugin({
	name: 'svelte-runes',
	setup(build) {
		const transpiler = new Transpiler({ loader: 'ts' });

		build.onLoad({ filter: runeModule }, async ({ path }) => {
			const source = transpiler.transformSync(await file(path.replace(query, '')).text());

			return {
				contents: compileModule(source, { filename: path, generate: 'client' }).js.code,
				loader: 'js',
			};
		});
	},
});

// The ESM build imports its `.wasm` as a module, which Bun loads as a file path, so `bun test` takes the CommonJS build
// in its place, which reads and instantiates the `.wasm` itself
plugin({
	name: 'nucleo-matcher-wasm',
	setup(build) {
		build.onLoad({ filter: nucleoModule }, () => ({
			contents: `export { NucleoMatcher } from './nucleo_wasm.cjs';`,
			loader: 'js',
		}));
	},
});
