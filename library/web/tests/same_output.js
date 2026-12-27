// The same Rove, in the browser: every example with a .out file, built
// with `rove build --web` (JavaScript) and `--wasm` (WebAssembly) and run
// here in Node.js through rove-web.js, must print exactly what it prints
// when run natively.
//
//   node library/web/tests/same_output.js [path/to/rove] [--js-only]
//
// The WebAssembly half needs clang with WebAssembly support (see
// docs/browser.md). Examples that use files or other programs, which a
// browser doesn't have, are skipped.

const { execFileSync, spawnSync } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");
const Rove = require("../rove-web.js");

const repo = path.resolve(__dirname, "../../..");
const rove = process.argv.slice(2).find((a) => !a.startsWith("--")) || path.join(repo, "target/release/rove");
const kinds = process.argv.includes("--js-only") ? ["js"] : ["js", "wasm"];
const SKIP = new Set(["checker.rv", "command_line.rv", "text_and_files.rv", "c_value_too_big.rv"]); // system.run, files, C
const NOT_AS_JS = new Set(["bytes.rv"]); // JavaScript text can't hold part of a letter

async function runOne(file, kind) {
  const out = fs.mkdtempSync(path.join(os.tmpdir(), "rove-web-test-"));
  const how = kind === "wasm" ? "--wasm" : "--web";
  const built = spawnSync(rove, ["build", file, how, "-o", out], { encoding: "utf8" });
  if (built.status !== 0) return built.stderr; // a mistake found before running
  const stem = path.basename(file).replace(/\.(rv|rove)$/, "");
  let text = "";
  const app = Rove.create({ print: (l) => (text += l + "\n"), printError: (l) => (text += l + "\n") });
  const cwd = process.cwd();
  process.chdir(path.dirname(file));
  try {
    if (kind === "wasm") await app.start(fs.readFileSync(path.join(out, stem + ".wasm")));
    else await app.start(path.join(out, stem + ".js"));
  } finally {
    process.chdir(cwd);
    fs.rmSync(out, { recursive: true, force: true });
  }
  return text;
}

(async () => {
  let passed = 0;
  let failed = 0;
  for (const folder of ["examples", "examples/errors"]) {
    for (const name of fs.readdirSync(path.join(repo, folder)).sort()) {
      if (!name.endsWith(".rv") || SKIP.has(name)) continue;
      const file = path.join(repo, folder, name);
      const expected = file.replace(/\.rv$/, ".out");
      if (!fs.existsSync(expected)) continue;
      const want = fs.readFileSync(expected, "utf8");
      for (const kind of kinds) {
        if (kind === "js" && NOT_AS_JS.has(name)) continue;
        const got = await runOne(file, kind);
        if (got.trimEnd() === want.trimEnd()) {
          passed++;
        } else {
          failed++;
          console.log(`✗ ${folder}/${name} (${kind})\n--- expected\n${want}\n--- got\n${got}`);
        }
      }
    }
  }
  console.log(`${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})();
