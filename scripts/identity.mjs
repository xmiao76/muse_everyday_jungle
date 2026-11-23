// Node side of the single identity source: reads the repo-root identity.json
// and implements the same slug/filename logic as jungle_core::identity
// (Rust). Keep the two implementations in lockstep — the unit vectors in
// crates/jungle-core/src/identity.rs and the conformance checks cover both.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

export function loadIdentity(root = process.cwd()) {
  const id = JSON.parse(readFileSync(join(root, 'identity.json'), 'utf8'));
  for (const k of ['gameVersion', 'model', 'codeAgent', 'modelPlatform', 'githubUrl', 'engineVersion', 'runtime']) {
    if (typeof id[k] !== 'string') throw new Error(`identity.json: field "${k}" missing or not a string`);
  }
  return id;
}

/// The game title, built from the identity parts (never hand-typed):
/// `Jungle — <model> · <code-agent>` plus ` · <model-platform>` whenever the
/// platform is non-empty. Parts verbatim (trimmed, not slugified).
export function gameTitle(id = loadIdentity()) {
  let title = `Jungle \u2014 ${id.model.trim()} \u00b7 ${id.codeAgent.trim()}`;
  if (id.modelPlatform.trim()) title += ` \u00b7 ${id.modelPlatform.trim()}`;
  return title;
}

/// Lowercase; every run of chars outside a-z0-9 collapses to one hyphen;
/// hyphens trimmed at the edges. (Identical to the Rust slugify.)
export function slugify(segment) {
  let out = '';
  let pending = false;
  for (const c of segment) {
    if (/[a-zA-Z0-9]/.test(c)) {
      if (pending && out) out += '-';
      pending = false;
      out += c.toLowerCase();
    } else {
      pending = true;
    }
  }
  return out;
}

/// jungle-<model>-<code-agent>[-<model-platform>]-<version>.wasm
/// Platform segment present iff non-empty; version keeps its dots.
export function arenaFilename(id = loadIdentity()) {
  for (const [label, v] of [['model', id.model], ['code-agent', id.codeAgent], ['game-version', id.gameVersion]]) {
    if (!slugify(v)) throw new Error(`identity field ${label} slugifies to empty`);
  }
  if (id.modelPlatform && !slugify(id.modelPlatform)) throw new Error('identity field model-platform slugifies to empty');
  let name = `jungle-${slugify(id.model)}-${slugify(id.codeAgent)}`;
  if (id.modelPlatform) name += `-${slugify(id.modelPlatform)}`;
  return `${name}-${id.gameVersion}.wasm`;
}
