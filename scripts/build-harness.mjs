// Pre-transpile the release component for the browser conformance host.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { transpile } from '@bytecodealliance/jco';

const bytes = readFileSync('release/jungle-muse-everyday-1.0.0.wasm');
const { files } = await transpile(bytes, {
  name: 'entrant',
  wasiShim: false,
  map: { 'jungle:arena/display': './display-shim.js' },
});
mkdirSync('harness/vendor', { recursive: true });
for (const [n, content] of Object.entries(files)) {
  if (n.endsWith('.d.ts')) continue;
  if (n.includes('..')) continue;
  const p = 'harness/vendor/' + n;
  mkdirSync('harness/vendor/' + n.split('/').slice(0, -1).join('/'), { recursive: true });
  writeFileSync(p, content);
}
writeFileSync('harness/vendor/display-shim.js', `
export function present(width, height, rgba) {
  const route = globalThis.__displayRoute;
  if (route) route({ width, height, rgba: Uint8Array.from(rgba) });
}
`);
console.log('harness/vendor ready:', Object.keys(files).join(', '));
