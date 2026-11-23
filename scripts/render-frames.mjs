// Render Arena frames from the exact release component to PNG evidence files.
import { deflateSync } from 'node:zlib';
import { writeFileSync, mkdirSync } from 'node:fs';
import { loadInstance } from '../conformance/host.mjs';
import { arenaFilename } from './identity.mjs';
import { Game } from '../conformance/rules.mjs';

function crc32(buf) {
  let table = crc32.table;
  if (!table) {
    table = crc32.table = Array.from({ length: 256 }, (_, n) => {
      let c = n;
      for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
      return c >>> 0;
    });
  }
  let c = 0xffffffff;
  for (const b of buf) c = table[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(body));
  return Buffer.concat([len, body, crc]);
}
export function rgbaToPng(width, height, rgba) {
  const raw = Buffer.alloc(height * (1 + width * 4));
  for (let y = 0; y < height; y++) {
    raw[y * (1 + width * 4)] = 0;
    Buffer.from(rgba.buffer, rgba.byteOffset + y * width * 4, width * 4).copy(raw, y * (1 + width * 4) + 1);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0); ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; ihdr[9] = 6;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', ihdr), chunk('IDAT', deflateSync(raw, { level: 9 })), chunk('IEND', Buffer.alloc(0)),
  ]);
}

mkdirSync('docs/evidence', { recursive: true });
const inst = await loadInstance(`release/${arenaFilename()}`, 'frame-evidence');
inst.init({ seat: 'red', difficulty: 'medium', seed: 1 });
const g = new Game('red');
const opening = g.snapshot();
writeFileSync('docs/evidence/arena-frame-unflipped.png', rgbaToPng(448, 576, inst.render(opening, false, 1000).rgba));
writeFileSync('docs/evidence/arena-frame-flipped.png', rgbaToPng(448, 576, inst.render(opening, true, 1000).rgba));
// mid-game + terminal frames from a short scripted sequence
g.apply([42, 35]); g.apply([14, 21]); g.apply([48, 41]);
writeFileSync('docs/evidence/arena-frame-midgame.png', rgbaToPng(448, 576, inst.render(g.snapshot(), false, 1000).rgba));
const term = { ...g.snapshot(), status: 'won', winner: 'red', reason: 'den' };
writeFileSync('docs/evidence/arena-frame-terminal.png', rgbaToPng(448, 576, inst.render(term, false, 1000).rgba));
console.log('wrote arena frame PNGs to docs/evidence/');
