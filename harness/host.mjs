// Browser conformance host: official referee + release entrant and/or fixture.
// Both seats render every committed revision (animated 200->1000 like the
// Arena, then settled 1000); either seat may be resynced with fresh instances.
import * as ref from './referee.mjs';
import { createFixture, fixtureRender } from './fixture.mjs';
import * as Entrant from './vendor/entrant.js';

const $ = (id) => document.getElementById(id);
const cvRed = $('cv-red'), cvBlue = $('cv-blue');
const ctxRed = cvRed.getContext('2d'), ctxBlue = cvBlue.getContext('2d');

function blit(ctx, frame) {
  const img = ctx.createImageData(448, 576);
  img.data.set(frame.rgba);
  ctx.putImageData(img, 0, 0);
}

function makeEntrantSeat(seat, seed) {
  const frames = [];
  return {
    label: 'entrant',
    init() { Entrant.game.init({ seat, difficulty: 'medium', seed }); },
    choose(snap, legal, budget) {
      globalThis.__displayRoute = () => {};
      return Entrant.game.chooseMove(snap, legal, budget);
    },
    render(snap, flipped, progress) {
      globalThis.__displayRoute = (f) => frames.push(f);
      Entrant.game.render(snap, flipped, progress);
      return frames[frames.length - 1];
    },
  };
}

function makeFixtureSeat(seat) {
  const display = { present(w, h, rgba) { display.last = { width: w, height: h, rgba }; } };
  const f = createFixture(display);
  return {
    label: 'fixture',
    init() { f.init({ seat, difficulty: 'medium', seed: 1 }); },
    choose(snap, legal) { return f.chooseMove(snap, legal); },
    render(snap, flipped, progress) {
      f.render(snap, flipped, progress);
      return display.last;
    },
  };
}

let seats = null, st = null, timer = 0, animate = true;

function log(msg) {
  const li = document.createElement('li');
  li.textContent = msg;
  $('log').appendChild(li);
  li.scrollIntoView({ block: 'nearest' });
}

function renderBoth(progresses) {
  const snap = ref.snapshotOf(st);
  // Red pane shows Red's perspective (unflipped), Blue pane flipped.
  for (const p of progresses) {
    blit(ctxRed, seats.red.render(snap, false, p));
    blit(ctxBlue, seats.blue.render(snap, true, p));
  }
}

function stepOnce() {
  if (!st || st.status !== 'playing') return false;
  const budget = Number($('budget').value);
  const snap = ref.snapshotOf(st);
  const legal = ref.legalMoves(st.board, st.toPlay);
  const seat = st.toPlay === 'red' ? seats.red : seats.blue;
  const t0 = performance.now();
  const idx = seat.choose(snap, legal, budget);
  const dt = performance.now() - t0;
  if (!(Number.isInteger(idx) && idx >= 0 && idx < legal.length)) {
    $('status').textContent = `FORFEIT: ${st.toPlay} returned ${idx}`;
    log(`FORFEIT: illegal index ${idx}`);
    return false;
  }
  const mv = legal[idx];
  ref.applyMove(st, mv.src, mv.dst);
  renderBoth(animate ? [200, 400, 600, 800, 1000] : [1000]);
  log(`rev ${st.rev}: ${st.toPlay === 'red' ? 'blue' : 'red'} ${mv.src}->${mv.dst} (${dt.toFixed(0)} ms) status=${st.status}${st.reason ? '/' + st.reason : ''}`);
  if (st.status !== 'playing') {
    $('status').textContent = `done: ${st.status} ${st.winner ?? ''} ${st.reason} at rev ${st.rev}`;
    $('btn-step').disabled = true;
  }
  return st.status === 'playing';
}

function newMatch() {
  const seed = Number($('seed').value) >>> 0;
  const mk = (which, seat) => which === 'entrant' ? makeEntrantSeat(seat, seed) : makeFixtureSeat(seat);
  seats = { red: mk($('seat-red').value, 'red'), blue: mk($('seat-blue').value, 'blue') };
  seats.red.init(); seats.blue.init();
  $('label-red').textContent = `Red — ${seats.red.label}`;
  $('label-blue').textContent = `Blue — ${seats.blue.label}`;
  st = ref.newGame('red');
  $('log').innerHTML = '';
  $('btn-step').disabled = false;
  $('btn-resync').disabled = false;
  $('status').textContent = 'playing…';
  renderBoth([1000]);
  log(`start: red=${seats.red.label} blue=${seats.blue.label} seed=${seed} budget=${$('budget').value}`);
}

$('btn-start').onclick = () => {
  window.clearInterval(timer);
  newMatch();
  timer = window.setInterval(() => { if (!stepOnce()) window.clearInterval(timer); }, animate ? 350 : 60);
};
$('btn-step').onclick = () => { window.clearInterval(timer); stepOnce(); };
$('btn-resync').onclick = () => {
  // Fresh instances, same match state (Arena resync path).
  const seed = Number($('seed').value) >>> 0;
  const mk = (which, seat) => which === 'entrant' ? makeEntrantSeat(seat, seed) : makeFixtureSeat(seat);
  seats = { red: mk($('seat-red').value, 'red'), blue: mk($('seat-blue').value, 'blue') };
  seats.red.init(); seats.blue.init();
  renderBoth([1000]);
  log('resync: both seats re-instantiated and re-rendered');
};
$('animate').onchange = (e) => { animate = e.target.checked; };
