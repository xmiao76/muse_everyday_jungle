// Single identity source reader: jungle_prompt.md §Identity.
// identity.json holds the raw constants; the title and the release filename
// are DERIVED here so info(), the menu, the filename and the README agree.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');

export function loadIdentity() {
  const raw = JSON.parse(readFileSync(join(ROOT, 'identity.json'), 'utf8'));
  const s = (v) => String(v ?? '').trim();
  return {
    model: s(raw.model),
    codeAgent: s(raw.codeAgent),
    modelPlatform: s(raw.modelPlatform),
    githubUrl: s(raw.githubUrl),
    gameVersion: s(raw.gameVersion),
    engineVersion: s(raw.engineVersion),
    runtime: s(raw.runtime),
  };
}

export function validateIdentity(id = loadIdentity()) {
  const errs = [];
  for (const [k, v] of Object.entries(id)) {
    if (v.length > 160) errs.push(`${k} exceeds 160 chars`);
  }
  for (const k of ['model', 'codeAgent', 'githubUrl', 'gameVersion', 'runtime']) {
    if (!id[k]) errs.push(`${k} must be non-empty`);
  }
  // engineVersion and modelPlatform may be empty (brief §admission #6).
  if (!id.githubUrl.startsWith('https://github.com/')) {
    errs.push('githubUrl must start with https://github.com/');
  }
  if (!/^[0-9]+\.[0-9]+\.[0-9]+$/.test(id.gameVersion)) {
    errs.push('gameVersion must look like MAJOR.MINOR.PATCH (dots kept verbatim in the filename)');
  }
  return errs;
}

/** Slugify one segment: lowercase, runs outside a-z0-9 collapse to one hyphen, trim edge hyphens. */
export function slugSegment(raw) {
  return String(raw)
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
}

/** Title in code from the identity constants (brief: never hand-typed). */
export function identityTitle(id = loadIdentity()) {
  let t = `Jungle — ${id.model} · ${id.codeAgent}`;
  if (id.modelPlatform) t += ` · ${id.modelPlatform}`;
  return t;
}

/** Release filename from the same constants. Platform segment present iff non-empty. */
export function arenaFilename(id = loadIdentity()) {
  const parts = ['jungle', slugSegment(id.model), slugSegment(id.codeAgent)];
  if (id.modelPlatform) parts.push(slugSegment(id.modelPlatform));
  parts.push(id.gameVersion);
  return parts.join('-') + '.wasm';
}
