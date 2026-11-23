// Fixture opponent: implements the same WIT-shaped interface in JS
// (info/init/choose-move/render), always returns legal index 0, and draws a
// deliberately distinguishable board (indigo night theme, rank-sized discs).
export const W = 448, H = 576, TILE = 64;

function tileXY(sq, flipped) {
  const cell = flipped ? 62 - sq : sq;
  return [(cell % 7) * TILE, Math.floor(cell / 7) * TILE];
}

export function fixtureRender(state, flipped) {
  const buf = new Uint8Array(W * H * 4);
  const put = (x, y, r, g, b) => {
    if (x < 0 || y < 0 || x >= W || y >= H) return;
    const i = (y * W + x) * 4;
    buf[i] = r; buf[i + 1] = g; buf[i + 2] = b; buf[i + 3] = 255;
  };
  const disc = (cx, cy, rad, rgb) => {
    for (let y = cy - rad; y <= cy + rad; y++)
      for (let x = cx - rad; x <= cx + rad; x++) {
        const dx = x - cx, dy = y - cy;
        if (dx * dx + dy * dy <= rad * rad) put(x, y, ...rgb);
      }
  };
  const RANKS = ['rat', 'cat', 'dog', 'wolf', 'leopard', 'tiger', 'lion', 'elephant'];
  for (let sq = 0; sq < 63; sq++) {
    const [x0, y0] = tileXY(sq, flipped);
    const water = new Set([22, 23, 25, 26, 29, 30, 32, 33, 36, 37, 39, 40]).has(sq);
    const base = water ? [32, 44, 92] : [38, 34, 68];
    for (let y = 0; y < TILE; y++)
      for (let x = 0; x < TILE; x++) put(x0 + x, y0 + y, ...base);
    for (let x = 0; x < TILE; x++) put(x0 + x, y0, 150, 130, 220);
    for (let y = 0; y < TILE; y++) put(x0, y0 + y, 150, 130, 220);
  }
  for (let sq = 0; sq < 63; sq++) {
    const c = state.board[sq];
    if (!c) continue;
    const [x0, y0] = tileXY(sq, flipped);
    const rad = 8 + RANKS.indexOf(c.kind) * 2;
    disc(x0 + 32, y0 + 32, rad, c.owner === 'red' ? [220, 90, 90] : [110, 170, 230]);
    disc(x0 + 32, y0 + 32, 4, [240, 240, 250]);
  }
  // orientation marker: gold corner = red perspective, silver = blue
  const marker = state.firstSide === 'red' !== flipped ? [232, 185, 60] : [200, 200, 210];
  for (let y = 0; y < 20; y++) for (let x = 0; x < 20; x++) put(x, y, ...marker);
  return buf;
}

export function createFixture(display) {
  return {
    info() {
      return {
        title: 'Index-Zero Fixture', gameVersion: '0.1.0', model: 'fixture', codeAgent: 'fixture',
        modelPlatform: '',
        githubUrl: 'https://github.com/muse-everyday/muse_everyday_jungle',
        engineVersion: '', runtime: 'js-fixture',
        rulesId: 'desktop-jungle-v2',
        rulesDigest: 'a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57',
      };
    },
    init() {},
    chooseMove(_state, legal) {
      if (!legal.length) return 0;
      return 0;
    },
    render(state, flipped, _progress) {
      display.present(W, H, fixtureRender(state, flipped));
    },
  };
}
