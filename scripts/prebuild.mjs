// Prebuild: ensure the release component exists, generate the classic-Wasm
// glue for the shell, and refresh generated web sources.
import { existsSync } from 'node:fs';
import { execSync } from 'node:child_process';
import { arenaFilename } from './identity.mjs';

const ARENA_FILE = arenaFilename();

const run = (cmd) => {
  console.log(`> ${cmd}`);
  execSync(cmd, { stdio: 'inherit', shell: 'powershell.exe' });
};

if (!existsSync('release/' + ARENA_FILE)) {
  run('cargo build --release --target wasm32-unknown-unknown -p jungle-core --features component');
  run(`wasm-tools component new target/wasm32-unknown-unknown/release/jungle_core.wasm -o release/${ARENA_FILE}`);
}
run('cargo build --release --target wasm32-unknown-unknown -p jungle-core --features web');
run('wasm-bindgen --target web --out-dir web/src/wasm --out-name engine target/wasm32-unknown-unknown/release/jungle_core.wasm');
run('node scripts/prepare-web.mjs');
console.log('prebuild complete');
