// Pre-transpile the release component for the browser conformance host.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { transpile } from '@bytecodealliance/jco';
import { arenaFilename } from './identity.mjs';

const ARENA_FILE = arenaFilename();
const bytes = readFileSync('release/' + ARENA_FILE);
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
// Stamp the derived release filename into the host page label (idempotent:
// matches the token or any previously stamped name).
const hostHtml = readFileSync('harness/index.html', 'utf8')
  .replace(/(__ARENA_FILE__|jungle-[\w.+~-]+\.wasm)/g, ARENA_FILE);
writeFileSync('harness/index.html', hostHtml);
console.log('harness/vendor ready:', Object.keys(files).join(', '));
