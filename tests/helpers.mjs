// Shared Node harness: transpile the release component once (jco), spawn
// isolated instances with a display shim, and load the classic web wasm.
import { readFileSync, writeFileSync, mkdirSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { pathToFileURL } from 'node:url';
import { transpile } from '@bytecodealliance/jco';
import { arenaFilename } from '../scripts/identity.mjs';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
export const WASM_PATH = join(ROOT, 'release', arenaFilename());

let jcoDir = null;
export async function ensureTranspiled() {
  if (jcoDir) return jcoDir;
  const bytes = readFileSync(WASM_PATH);
  const { files } = await transpile(bytes, {
    name: 'entrant',
    wasiShim: false,
    map: { 'jungle:arena/display': './display-shim.js' },
  });
  const dir = join(tmpdir(), 'entrant-jco');
  mkdirSync(dir, { recursive: true });
  for (const [n, content] of Object.entries(files)) {
    const p = join(dir, n);
    mkdirSync(join(dir, n.split('/').slice(0, -1).join('/')), { recursive: true });
    writeFileSync(p, content);
  }
  writeFileSync(join(dir, 'display-shim.js'), `
export function present(width, height, rgba) {
  globalThis.__frames.push({ width, height, rgba: Uint8Array.from(rgba) });
}
`);
  jcoDir = dir;
  return dir;
}

export async function instantiateEntrant() {
  const dir = await ensureTranspiled();
  const js = readdirSync(dir).find((n) => n === 'entrant.js');
  const frames = [];
  globalThis.__frames = frames;
  const mod = await import(pathToFileURL(join(dir, js)).href + `?x=${Math.random()}`);
  if (typeof mod.$init === 'function') await mod.$init();
  const game = mod.game ?? mod['jungle:arena/game@1.0.0'];
  // All instances share one display shim; select this instance's buffer
  // before driving it.
  return { game, frames, use: () => { globalThis.__frames = frames; } };
}

// ---- classic web wasm (same Rust core) ----
let webWasm = null;
export async function loadWebWasm() {
  if (webWasm) return webWasm;
  const gluePath = join(ROOT, 'web', 'src', 'wasm', 'engine.js');
  const wasmBytes = readFileSync(join(ROOT, 'web', 'src', 'wasm', 'engine_bg.wasm'));
  const mod = await import(pathToFileURL(gluePath).href);
  await mod.default(wasmBytes);
  webWasm = mod;
  return mod;
}

// ---- deterministic RNG ----
export function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a |= 0; a = (a + 0x6D2B79F5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
