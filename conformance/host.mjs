// Browser-free conformance host: transpiles the exact release component with
// @bytecodealliance/jco-transpile 0.24.0, supplies only display.present, and
// referees full matches with the independent JS referee (rules.mjs).
import { transpileBytes } from '@bytecodealliance/jco-transpile';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { Game, legalMoves } from './rules.mjs';

let counter = 0;

export class ComponentInstance {
  constructor(game, label) {
    this.game = game;
    this.label = label;
    this.frames = [];
  }
  info() { return this.game.info(); }
  init(settings) { this.game.init(settings); }
  chooseMove(snapshot, legal, budget) { return this.game.chooseMove(snapshot, legal, budget); }
  render(snapshot, flipped, progress) {
    const prev = globalThis.__junglePresent;
    const framesBefore = this.frames.length;
    globalThis.__junglePresent = (w, h, rgba) => {
      this.frames.push({ width: w, height: h, rgba: Uint8Array.from(rgba) });
    };
    try {
      this.game.render(snapshot, flipped, progress);
    } finally {
      globalThis.__junglePresent = prev;
    }
    const produced = this.frames.length - framesBefore;
    if (produced !== 1) throw new Error(`${this.label}: render produced ${produced} frames, expected 1`);
    const f = this.frames[this.frames.length - 1];
    if (f.width !== 448 || f.height !== 576 || f.rgba.length !== 1_032_192) {
      throw new Error(`${this.label}: bad frame ${f.width}x${f.height} ${f.rgba.length} bytes`);
    }
    return f;
  }
}

export async function loadInstance(wasmPath, label) {
  const bytes = new Uint8Array(readFileSync(wasmPath));
  const safe = `${label.replace(/[^a-z0-9-]/gi, '_')}-${counter++}`;
  const dir = join(process.cwd(), 'build/conformance', safe);
  const { files } = await transpileBytes(bytes, { name: safe });
  const entries = files instanceof Map ? files.entries() : Object.entries(files);
  for (const [name, content] of entries) {
    const p = join(dir, name);
    mkdirSync(dirname(p), { recursive: true });
    let data = content;
    if (name.endsWith('.js')) {
      let text = Buffer.from(content).toString('utf8');
      text = text.replace('from "jungle:arena/display"', 'from "./display-shim.js"');
      data = Buffer.from(text, 'utf8');
    }
    writeFileSync(p, data);
  }
  writeFileSync(join(dir, 'display-shim.js'),
    'export function present(w, h, rgba) { if (globalThis.__junglePresent) globalThis.__junglePresent(w, h, rgba); }\n');
  const mod = await import(pathToFileURL(join(dir, `${safe}.js`)).href);
  const game = mod.game || mod['jungle:arena/game@1.0.0'];
  if (!game) throw new Error('generated module has no game export');
  return new ComponentInstance(game, label);
}

/// Play a full match. redInst/blueInst are already init()'d for their seats.
/// Renders every revision on both instances. Returns the referee result.
export function playMatch(redInst, blueInst, { seed = 20261120, budget = 20000, difficulty = 'medium', first = 'red', maxPlies = 2000, renderProgress = [1000] } = {}) {
  const game = new Game(first);
  const seats = { red: redInst, blue: blueInst };
  const flippedFor = { red: false, blue: true };
  const renderAll = () => {
    const snap = game.snapshot();
    for (const side of ['red', 'blue']) {
      for (const p of renderProgress) seats[side].render(snap, flippedFor[side], p);
    }
  };
  renderAll();
  let plies = 0;
  while (game.status === 'playing') {
    if (++plies > maxPlies) throw new Error('match did not terminate');
    const snap = game.snapshot();
    const legal = legalMoves(game.board, game.toPlay).map(([src, dst]) => ({ src, dst }));
    if (legal.length === 0) throw new Error('referee: no legal moves but status playing');
    const active = seats[game.toPlay];
    const idx = active.chooseMove(snap, legal, budget);
    if (!Number.isInteger(idx) || idx < 0 || idx >= legal.length) {
      return { status: 'forfeited', winner: game.toPlay === 'red' ? 'blue' : 'red', reason: 'invalid-move', plies, rev: game.rev };
    }
    game.apply([legal[idx].src, legal[idx].dst]);
    renderAll();
  }
  return { status: game.status, winner: game.winner, reason: game.reason, plies, rev: game.rev, history: game.history };
}
