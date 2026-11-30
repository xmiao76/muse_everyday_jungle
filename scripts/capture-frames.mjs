// Capture Arena frames (both orientations + terminal) as PNG evidence.
import { instantiateEntrant } from '../tests/helpers.mjs';
import * as ref from '../harness/referee.mjs';
import { writeFileSync } from 'node:fs';
import { deflateSync } from 'node:zlib';

function crc32(buf) {
  let c, table;
  if (!crc32.t) {
    table = crc32.t = new Int32Array(256);
    for (let n = 0; n < 256; n++) {
      c = n;
      for (let k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ (c >>> 1) : c >>> 1;
      table[n] = c;
    }
  } else table = crc32.t;
  let crc = 0xFFFFFFFF;
  for (let i = 0; i < buf.length; i++) crc = table[(crc ^ buf[i]) & 0xFF] ^ (crc >>> 8);
  return (crc ^ 0xFFFFFFFF) >>> 0;
}
function png(w, h, rgba) {
  const raw = Buffer.alloc((w * 4 + 1) * h);
  for (let y = 0; y < h; y++) {
    raw[y * (w * 4 + 1)] = 0;
    Buffer.from(rgba.subarray(y * w * 4, (y + 1) * w * 4)).copy(raw, y * (w * 4 + 1) + 1);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8; ihdr[9] = 6;
  const idat = deflateSync(raw, { level: 9 });
  const chunk = (type, data) => {
    const len = Buffer.alloc(4); len.writeUInt32BE(data.length, 0);
    const body = Buffer.concat([Buffer.from(type), data]);
    const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(body), 0);
    return Buffer.concat([len, body, crc]);
  };
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', ihdr), chunk('IDAT', idat), chunk('IEND', Buffer.alloc(0)),
  ]);
}

const { game, frames, use } = await instantiateEntrant();
game.init({ seat: 'red', difficulty: 'medium', seed: 1 });
const snapOf = (st) => ref.snapshotOf(st);

const open = ref.newGame('red');
use(); game.render(snapOf(open), false, 1000);
writeFileSync('screenshots/arena-opening-unflipped.png', png(448, 576, frames[0].rgba));
use(); game.render(snapOf(open), true, 1000);
writeFileSync('screenshots/arena-opening-flipped.png', png(448, 576, frames[frames.length - 1].rgba));

// mid-game: 20 plies of entrant self-play at 20k
const st = ref.newGame('red');
for (let i = 0; i < 20 && st.status === 'playing'; i++) {
  const snap = snapOf(st);
  const legal = ref.legalMoves(st.board, st.toPlay);
  const idx = game.chooseMove(snap, legal, 20000);
  ref.applyMove(st, legal[idx].src, legal[idx].dst);
}
use(); game.render(snapOf(st), false, 1000);
writeFileSync('screenshots/arena-midgame.png', png(448, 576, frames[frames.length - 1].rgba));

// terminal: force a den win and render settled
const term = ref.newGame('red');
term.board = Array(63).fill(null);
term.board[2] = { owner: 'red', kind: 'cat' };
term.board[0] = { owner: 'blue', kind: 'rat' };
ref.applyMove(term, 2, 3);
use(); game.render(snapOf(term), false, 1000);
writeFileSync('screenshots/arena-terminal.png', png(448, 576, frames[frames.length - 1].rgba));
console.log('frames captured', { rev: st.rev, status: st.status });
