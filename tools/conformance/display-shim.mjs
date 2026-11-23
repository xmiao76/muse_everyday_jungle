// Host side of `jungle:arena/display`. jco-transpiled entrants import
// `present` from the bare specifier "jungle:arena/display"; hosts map that
// specifier to this module (Node loader hook / browser import map).
// `present` fires synchronously during a render() call, so the host sets
// the active sink immediately before calling render().
export function present(width, height, rgba) {
  const sink = globalThis.__junglePresent;
  if (sink) sink(width, height, rgba);
}
