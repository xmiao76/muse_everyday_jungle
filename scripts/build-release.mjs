// One-command release build:
//   node scripts/build-release.mjs
// Produces release/jungle-<id>-<version>.wasm and release/index.html
// (single self-contained file embedding the standalone game, the engine
// wasm for the Worker/fallback, and the exact component bytes for the
// Download Arena .wasm action), plus release/SHA256.txt.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const root = process.cwd();
const sha256 = (buf) => createHash("sha256").update(buf).digest("hex");
const run = (cmd, args) => {
  console.log(`> ${cmd} ${args.join(" ")}`);
  execFileSync(cmd, args, { stdio: "inherit", shell: process.platform === "win32" });
};

// --- identity (single source) ---
const identity = {};
for (const line of readFileSync(join(root, "identity.toml"), "utf8").split("\n")) {
  const m = line.match(/^(\w+)\s*=\s*"(.*)"\s*$/);
  if (m) identity[m[1]] = m[2];
}
const componentName = `jungle-${identity.id}-${identity.version}.wasm`;

// Component sources must carry the same identity (info() is compiled in).
const componentSrc = readFileSync(join(root, "crates/component/src/lib.rs"), "utf8");
for (const [key, needle] of [
  ["title", identity.title], ["version", identity.version],
  ["github_url", identity.github_url], ["model", identity.model],
  ["code_agent", identity.code_agent],
]) {
  if (!componentSrc.includes(`"${needle}"`)) {
    throw new Error(`identity drift: crates/component/src/lib.rs does not contain ${key}="${needle}" from identity.toml`);
  }
}
if (identity.github_url.includes("OWNER")) {
  console.warn("WARNING: github_url still contains the OWNER placeholder — replace it before Arena upload.");
}

// --- rules digest gate ---
const rulesBytes = readFileSync(join(root, "rules/desktop-jungle-v2.json"));
const rulesDigest = sha256(rulesBytes);
if (rulesDigest !== "a457bbc009e975a9eafe5ff1f8fa40ca2548f2a689b121c8c4ed99dd0f3fdc57") {
  throw new Error(`rules profile digest mismatch: ${rulesDigest}`);
}
console.log(`rules digest OK: ${rulesDigest}`);

// --- build wasm crates ---
run("cargo", ["build", "-p", "jungle-component", "-p", "jungle-fixture", "-p", "jungle-webengine", "--target", "wasm32-unknown-unknown", "--release"]);
const wasmDir = join(root, "target/wasm32-unknown-unknown/release");
const compDir = join(root, "target/components");
mkdirSync(compDir, { recursive: true });
mkdirSync(join(root, "release"), { recursive: true });

const wrap = (core, out) => {
  const embedded = join(compDir, out.split(/[\\/]/).pop().replace(/\.wasm$/, ".embedded.wasm"));
  run("wasm-tools", ["component", "embed", "wit", core, "-o", embedded]);
  run("wasm-tools", ["component", "new", embedded, "-o", out]);
};
wrap(join(wasmDir, "jungle_component.wasm"), join(root, "release", componentName));
wrap(join(wasmDir, "jungle_fixture.wasm"), join(compDir, "fixture.wasm"));

const componentBytes = readFileSync(join(root, "release", componentName));
if (componentBytes.length > 25_165_824) throw new Error("component exceeds 24 MiB");
if (!componentBytes.subarray(0, 8).equals(Buffer.from([0x00, 0x61, 0x73, 0x6d, 0x0d, 0x00, 0x01, 0x00]))) {
  throw new Error("component header is not the Component Model preamble");
}
const componentSha = sha256(componentBytes);
console.log(`component: ${componentName} ${componentBytes.length} bytes sha256=${componentSha}`);

const engineBytes = readFileSync(join(wasmDir, "jungle_webengine.wasm"));

// --- assemble single-file page ---
const engineClient = readFileSync(join(root, "web/engine-client.js"), "utf8");
const expand = (s) => s.replace("/*__ENGINE_CLIENT__*/", engineClient);
const appJs = expand(readFileSync(join(root, "web/app.js"), "utf8"));
const workerSource = expand(readFileSync(join(root, "web/worker.js"), "utf8"));
const css = readFileSync(join(root, "web/style.css"), "utf8");
let html = readFileSync(join(root, "web/index.template.html"), "utf8");
const emeraldJson = JSON.stringify({
  identity: {
    title: identity.title, version: identity.version, model: identity.model,
    codeAgent: identity.code_agent, engineVersion: identity.engine_version,
    runtime: identity.runtime, githubUrl: identity.github_url,
    rulesId: "desktop-jungle-v2", rulesDigest,
  },
  componentBase64: componentBytes.toString("base64"),
  engineBase64: engineBytes.toString("base64"),
  componentFilename: componentName,
  componentSha256: componentSha,
  workerSource,
}).replace(/<\/script/gi, "<\\/script");
html = html
  .replace("/*__CSS__*/", css)
  .replace("/*__EMERALD_JSON__*/", emeraldJson)
  .replace("/*__APP_JS__*/", appJs.replace(/<\/script/gi, "<\\/script"));
writeFileSync(join(root, "release/index.html"), html);

// --- hashes ---
const indexBytes = readFileSync(join(root, "release/index.html"));
const indexSha = sha256(indexBytes);
writeFileSync(
  join(root, "release/SHA256.txt"),
  `${componentSha}  ${componentName}\n${indexSha}  index.html\n`
);
console.log(`index.html: ${indexBytes.length} bytes sha256=${indexSha}`);
console.log("Release build complete: release/index.html + release/" + componentName);
