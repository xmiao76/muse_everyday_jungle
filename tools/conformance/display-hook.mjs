// Node module customization hook: resolve the bare WIT import specifier.
import { pathToFileURL } from "node:url";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const shim = pathToFileURL(join(dirname(fileURLToPath(import.meta.url)), "display-shim.mjs")).href;

export async function resolve(specifier, context, nextResolve) {
  if (specifier === "jungle:arena/display") {
    return { url: shim, shortCircuit: true };
  }
  return nextResolve(specifier, context);
}
