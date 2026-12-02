// A tiny JavaScript module, for from_js.rv to load.
export function slugify(words) {
  return words.toLowerCase().trim().replace(/[^a-z0-9]+/g, "-");
}
