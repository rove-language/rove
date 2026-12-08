// A tiny JavaScript module whose main thing is one function, its default
// export, the way many npm packages are made. from_js.rv calls it.
export default function shout(words) {
  return words.toUpperCase() + "!";
}
