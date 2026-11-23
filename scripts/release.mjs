// One-command release: rules gate -> component -> web build -> release files.
import { readFileSync, writeFileSync, copyFileSync, readdirSync, rmSync, existsSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { execSync } from 'node:child_process';
import { arenaFilename } from './identity.mjs';

const ARENA_FILE = arenaFilename();

const run = (cmd) => {
  console.log(`> ${cmd}`);
  execSync(cmd, { stdio: 'inherit', shell: 'powershell.exe' });
};
const sha = (p) => createHash('sha256').update(readFileSync(p)).digest('hex');

const RULES_DIGEST = 'a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57';

// 1. Rules gate.
const rulesHash = sha('rules/desktop-jungle-v2.json');
if (rulesHash !== RULES_DIGEST) {
  console.error(`rules digest mismatch: ${rulesHash}`);
  process.exit(1);
}
console.log(`rules OK (${rulesHash})`);

// 2. Arena component.
run('cargo build --release --target wasm32-unknown-unknown -p jungle-core --features component');
run(`wasm-tools component new target/wasm32-unknown-unknown/release/jungle_core.wasm -o release/${ARENA_FILE}`);
const compHash = sha('release/' + ARENA_FILE);
console.log(`component: release/${ARENA_FILE} sha256 ${compHash}`);

// 3. Web build.
run('node scripts/prebuild.mjs');
run('npx vite build --config web/vite.config.ts');

// 4. Single-file release page.
copyFileSync('build-web/index.html', 'release/index.html');
const pageHash = sha('release/index.html');
console.log(`page: release/index.html sha256 ${pageHash}`);

// 5. Hashes. Drop any stale entrant artifact from a previous identity.
for (const f of readdirSync('release')) {
  if (f.endsWith('.wasm') && f !== ARENA_FILE) {
    console.log(`removing stale entrant ${f}`);
    rmSync('release/' + f);
  }
}
writeFileSync(
  'release/SHA256.txt',
  `SHA-256 (release artifacts, ${new Date().toISOString()})\n` +
  `${compHash}  ${ARENA_FILE}\n` +
  `${pageHash}  index.html\n`,
);

// 6. Admission gate against the release binary.
run('node tests/admission.mjs');
console.log('\nRELEASE OK — commit release/* together.');
