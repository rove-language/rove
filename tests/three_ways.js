// Three ways, one answer: run every Rove program natively (C), as
// JavaScript, and as WebAssembly, and check all three print the same.
//
//   node tests/three_ways.js [--no-wasm] [--rove path/to/rove] FOLDER_OR_FILE...
//
// It finds .rv files, and ```rove blocks in .md files (each block is one
// program; blocks marked ignore, check, file= or needs= are left out).
// stdin= and args= on a block are given to the program. WebAssembly runs
// through rove-web.js, which has no keyboard or arguments, so programs
// that need either run only as C and JavaScript.
//
// A program may differ only where a way can't do something (C code in
// JavaScript, the network or files in a browser); those differences are
// listed as "expected", with the reason.

const { spawnSync } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");

const repo = path.resolve(__dirname, "..");
const argv = process.argv.slice(2);
const roveAt = argv.indexOf("--rove");
const rove = roveAt >= 0 ? path.resolve(argv[roveAt + 1]) : path.join(repo, "target/release/rove");
const useWasm = !argv.includes("--no-wasm");
const verbose = argv.includes("--verbose");
const targets = argv.filter((a, i) => !a.startsWith("--") && argv[i - 1] !== "--rove");
const Rove = require(path.join(repo, "library/web/rove-web.js"));

// ---- Finding programs ----

function* walk(p) {
  const st = fs.statSync(p);
  if (st.isDirectory()) {
    for (const name of fs.readdirSync(p).sort()) {
      if (name === "target" || name === "node_modules" || name.startsWith(".")) continue;
      yield* walk(path.join(p, name));
    }
  } else yield p;
}

function blocksOf(file) {
  const text = fs.readFileSync(file, "utf8");
  const found = [];
  const re = /^```rove([^\n]*)\n([\s\S]*?)^```\s*$/gm;
  let m;
  while ((m = re.exec(text))) {
    const info = m[1].trim();
    if (/\b(ignore|check)\b|\bfile=|\bneeds=/.test(info)) continue;
    const line = text.slice(0, m.index).split("\n").length;
    const stdin = /stdin=(\S+)/.exec(info);
    const args = /args="([^"]*)"/.exec(info);
    found.push({
      name: `${path.relative(process.cwd(), file)}:${line}`,
      code: m[2],
      stdin: stdin ? stdin[1].replace(/\\n/g, "\n") + "\n" : "",
      args: args ? args[1].split(" ") : [],
      test: /\btest\b/.test(info),
    });
  }
  return found;
}

function programs() {
  const all = [];
  for (const t of targets) {
    for (const file of walk(t)) {
      if (/\.(rv|rove)$/.test(file)) {
        const stdinFile = file.replace(/\.(rv|rove)$/, ".in");
        all.push({
          name: path.relative(process.cwd(), file),
          file,
          code: fs.readFileSync(file, "utf8"),
          stdin: fs.existsSync(stdinFile) ? fs.readFileSync(stdinFile, "utf8") : "",
          args: [],
          test: /^test\s/m.test(fs.readFileSync(file, "utf8")),
        });
      } else if (file.endsWith(".md")) all.push(...blocksOf(file));
    }
  }
  return all;
}

// ---- Running one program three ways ----

const LIMIT = 30000;

function run(cmd, args, opts) {
  const r = spawnSync(cmd, args, { encoding: "utf8", timeout: LIMIT, maxBuffer: 64 << 20, ...opts });
  if (r.error && r.error.code === "ETIMEDOUT") return { text: "(timed out)", code: "timeout" };
  return { text: (r.stdout || "") + (r.stderr || ""), code: r.status };
}

// A program from a .md block runs in a folder of its own, as main.rv; a
// file runs where it is, so it finds what's beside it.
function placed(p) {
  if (p.file) return { dir: path.dirname(p.file), main: path.basename(p.file), done() {} };
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "rove-3w-"));
  fs.writeFileSync(path.join(dir, "main.rv"), p.code);
  return { dir, main: "main.rv", done: () => fs.rmSync(dir, { recursive: true, force: true }) };
}

async function wasmRun(dir, main) {
  const out = fs.mkdtempSync(path.join(os.tmpdir(), "rove-3w-web-"));
  try {
    const built = run(rove, ["build", main, "--wasm", "-o", out], { cwd: dir });
    if (built.code !== 0) return built;
    const stem = main.replace(/\.(rv|rove)$/, "");
    let text = "";
    let code = 0;
    const app = Rove.create({
      print: (l) => (text += l + "\n"),
      printError: (l) => (text += l + "\n"),
      onStop: () => (code = 1),
      onExit: (c) => (code = c),
    });
    const cwd = process.cwd();
    process.chdir(dir);
    try {
      await app.start(fs.readFileSync(path.join(out, stem + ".wasm")));
    } catch (e) {
      text += `(rove-web.js threw: ${e && e.message})\n`;
      code = "threw";
    } finally {
      process.chdir(cwd);
    }
    return { text, code };
  } finally {
    fs.rmSync(out, { recursive: true, force: true });
  }
}

// Why a way may rightly print something else, or nothing if it shouldn't.
function expectedReason(p, kind, got) {
  const code = p.code;
  if (kind !== "c" && (/^\s*use c\b/m.test(code) || /^\s*c fn\b/m.test(code))) return "C code runs only natively";
  if (kind !== "c" && (/^\s*use cpp\b/m.test(code) || /^\s*cpp fn\b/m.test(code))) return "C++ code runs only natively";
  if (kind !== "c" && /\buse net\b/.test(code)) return "the network needs rove run";
  if (kind !== "c" && kind !== "wasm" && /\.slice_bytes\(/.test(code)) return "JavaScript's text can't hold part of a letter";
  if (kind === "wasm" && got && /runs on the server, so a page can't call it/.test(got.text)) return "a page can't call a server fn";
  if (/\buse js\b/.test(code)) return "the js library talks to a web page, and each way has a different one (or none)";
  if (kind === "wasm" && /\buse (files|system|process)\b/.test(code)) return "a browser has no files or other programs";
  if (kind !== "c" && (/\bstopped_while\b/.test(code) || (/\buse process\b/.test(code) && got && /stopped after/.test(got.text))))
    return "JavaScript can't see why a program it stopped was stuck";
  if (/\buse random\b/.test(code) && !/random\.seed\(/.test(code)) return "random numbers without a seed differ from run to run";
  if (kind !== "c" && /\bawait first\(/.test(code)) return "tasks run one after another, so the first in the list always wins";
  if (/\buse time\b/.test(code) && /time\.(now|seconds|clock|today)/.test(code)) return "the time differs from run to run";
  if (kind === "wasm" && /\btime\.sleep\(/.test(code)) return "time.sleep stops in a browser, which mustn't freeze the page";
  if (kind === "wasm" && (/\binput\(/.test(code) || p.args.length)) return "rove-web.js has no keyboard or arguments";
  return null;
}

function normal(text) {
  return text.replace(/\r\n/g, "\n").trimEnd();
}

(async () => {
  const all = programs();
  let same = 0;
  const expected = [];
  const differ = [];
  for (const p of all) {
    const at = placed(p);
    try {
      const cmd = p.test ? ["test", at.main] : ["run", at.main, ...p.args];
      const c = run(rove, cmd, { cwd: at.dir, input: p.stdin });
      const jsCmd = p.test ? ["test", "--js", at.main] : ["run", "--js", at.main, ...p.args];
      const js = run(rove, jsCmd, { cwd: at.dir, input: p.stdin });
      const ways = [["js", js]];
      if (useWasm && !p.test) {
        const reason = expectedReason(p, "wasm");
        if (!reason) ways.push(["wasm", await wasmRun(at.dir, at.main)]);
      }
      let ok = true;
      for (const [kind, got] of ways) {
        const sameText = normal(got.text) === normal(c.text);
        const sameCode = (got.code === 0) === (c.code === 0);
        if (sameText && sameCode) continue;
        const reason = expectedReason(p, kind, got);
        if (reason) {
          expected.push(`${p.name} (${kind}): ${reason}`);
          continue;
        }
        ok = false;
        differ.push({ name: p.name, kind, c, got });
      }
      if (ok) same++;
      if (verbose) console.log(`${ok ? "✓" : "✗"} ${p.name}`);
    } finally {
      at.done();
    }
  }
  for (const d of differ) {
    console.log(`✗ ${d.name}: C and ${d.kind} differ`);
    console.log(`--- C (exit ${d.c.code})\n${d.c.text}--- ${d.kind} (exit ${d.got.code})\n${d.got.text}`);
  }
  if (expected.length) console.log(`Expected differences:\n  ${expected.join("\n  ")}`);
  console.log(`${all.length} programs: ${same} the same every way, ${differ.length} differences to look at, ${expected.length} expected`);
  process.exit(differ.length ? 1 : 0);
})();
