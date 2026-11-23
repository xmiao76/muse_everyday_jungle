// One-command release build:
//   cargo builds -> Arena component -> web engine -> release/index.html
// Writes release/<arena filename from identity.json>, release/index.html,
// release/SHA256.txt. Identity/filename come from scripts/identity.mjs.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { arenaFilename, gameTitle, loadIdentity } from './identity.mjs';

const ROOT = process.cwd();
const IDENTITY = loadIdentity(ROOT);
const GAME_TITLE = gameTitle(IDENTITY);
const ARENA_FILE = arenaFilename(IDENTITY);
const EXPECTED_DIGEST = 'a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57';
const sha256 = (buf) => createHash('sha256').update(buf).digest('hex');
function run(cmd, args, opts = {}) {
  console.log(`$ ${cmd} ${args.join(' ')}`);
  execFileSync(cmd, args, { stdio: 'inherit', cwd: ROOT, shell: false, ...opts });
}
function runWin(cmd, args) {
  // cargo / wasm-tools / wasm-bindgen are .exe on Windows; execFileSync handles them.
  run(cmd, args);
}

// 0. Rules digest guard (Milestone 1)
const rulesBytes = readFileSync(join(ROOT, 'rules/desktop-jungle-v2.json'));
const digest = sha256(rulesBytes);
if (digest !== EXPECTED_DIGEST) {
  console.error(`rules digest mismatch: ${digest} != ${EXPECTED_DIGEST}`);
  process.exit(1);
}
console.log(`rules digest OK: ${digest}`);

// 1. Tests
runWin('cargo', ['test', '-p', 'jungle-core']);

// 2. Arena component (+ test opponents into build/)
runWin('cargo', ['build', '-p', 'jungle-arena', '-p', 'fixture-opponent', '-p', 'baseline-opponent', '--target', 'wasm32-unknown-unknown', '--release']);
mkdirSync(join(ROOT, 'release'), { recursive: true });
mkdirSync(join(ROOT, 'build'), { recursive: true });
const coreArena = join(ROOT, 'target/wasm32-unknown-unknown/release/jungle_arena.wasm');
runWin('wasm-tools', ['component', 'new', coreArena, '-o', join(ROOT, 'release', ARENA_FILE)]);
runWin('wasm-tools', ['component', 'new', join(ROOT, 'target/wasm32-unknown-unknown/release/fixture_opponent.wasm'), '-o', join(ROOT, 'build/fixture-opponent.wasm')]);
runWin('wasm-tools', ['component', 'new', join(ROOT, 'target/wasm32-unknown-unknown/release/baseline_opponent.wasm'), '-o', join(ROOT, 'build/baseline-opponent.wasm')]);

// inspect final component world
console.log('$ wasm-tools component wit release/' + ARENA_FILE);
const witOut = execFileSync('wasm-tools', ['component', 'wit', join(ROOT, 'release', ARENA_FILE)], { cwd: ROOT, encoding: 'utf8' });
console.log(witOut);
if (!witOut.includes('jungle:arena/display@1.0.0') || !witOut.includes('jungle:arena/game@1.0.0')) {
  console.error('component WIT does not match the competitor world');
  process.exit(1);
}
if (/wasi:/i.test(witOut)) {
  console.error('component imports WASI — forbidden');
  process.exit(1);
}

// 3. Standalone web engine (wasm-bindgen, no-modules for Blob worker use)
runWin('cargo', ['build', '-p', 'jungle-web-engine', '--target', 'wasm32-unknown-unknown', '--release']);
runWin('wasm-bindgen', ['--target', 'no-modules', '--no-typescript', '--out-dir', join(ROOT, 'build/web-engine'),
  join(ROOT, 'target/wasm32-unknown-unknown/release/jungle_web_engine.wasm')]);

// 4. Assemble single-file release/index.html
const arenaBytes = readFileSync(join(ROOT, 'release', ARENA_FILE));
if (arenaBytes.length > 25_165_824) { console.error('arena wasm exceeds 24 MiB'); process.exit(1); }
if (arenaBytes.subarray(0, 8).toString('hex') !== '0061736d0d000100') { console.error('arena wasm is not a component'); process.exit(1); }
const arenaSha = sha256(arenaBytes);
const engineBytes = readFileSync(join(ROOT, 'build/web-engine/jungle_web_engine_bg.wasm'));
const glue = readFileSync(join(ROOT, 'build/web-engine/jungle_web_engine.js'), 'utf8');

let workerSrc = readFileSync(join(ROOT, 'apps/web/src/worker.js'), 'utf8');
workerSrc = workerSrc.replace('/*__ENGINE_GLUE__*/', () => glue);
workerSrc = workerSrc.replace('__ENGINE_WASM_B64__', engineBytes.toString('base64'));

let mainJs = readFileSync(join(ROOT, 'apps/web/src/main.js'), 'utf8');
mainJs = mainJs.replace('__IDENTITY_JSON__', () => JSON.stringify({ ...IDENTITY, title: GAME_TITLE }));
mainJs = mainJs.replace('__ARENA_FILENAME_JSON__', () => JSON.stringify(ARENA_FILE));
mainJs = mainJs.replace('__ARENA_WASM_B64__', arenaBytes.toString('base64'));
mainJs = mainJs.replace('__ARENA_SHA256__', arenaSha);
mainJs = mainJs.replace('__WORKER_SRC_JSON__', () => JSON.stringify(workerSrc));
mainJs = mainJs.replace('__ENGINE_GLUE_JSON__', () => JSON.stringify(glue));
mainJs = mainJs.replace('__ENGINE_WASM_B64__', engineBytes.toString('base64'));
mainJs = mainJs.replaceAll('</script', '<\\/script');

const css = readFileSync(join(ROOT, 'apps/web/src/style.css'), 'utf8');
let html = readFileSync(join(ROOT, 'apps/web/index.template.html'), 'utf8');
html = html.replaceAll('__GAME_TITLE__', () => GAME_TITLE);
html = html.replaceAll('__GAME_VERSION__', () => IDENTITY.gameVersion);
html = html.replace('/*__CSS__*/', () => css);
html = html.replace('/*__MAIN_JS__*/', () => mainJs);
if (html.includes('__ARENA') || html.includes('__WORKER') || html.includes('__ENGINE') || html.includes('__IDENTITY') || html.includes('__GAME_') || html.includes('__MAIN_JS__') || html.includes('__CSS__')) {
  console.error('unreplaced template token remains');
  process.exit(1);
}
writeFileSync(join(ROOT, 'release/index.html'), html);
const htmlSha = sha256(Buffer.from(html, 'utf8'));
writeFileSync(join(ROOT, 'release/SHA256.txt'),
  `${arenaSha}  ${ARENA_FILE}\n${htmlSha}  index.html\n`);
console.log(`release/${ARENA_FILE}: ${arenaBytes.length} bytes sha256=${arenaSha}`);
console.log(`release/index.html: ${Buffer.byteLength(html)} bytes sha256=${htmlSha}`);
console.log('Release build complete.');
