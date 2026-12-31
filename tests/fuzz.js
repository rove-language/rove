// Throw random programs at the compiler, to find what breaks it.
//
//   node tests/fuzz.js make [COUNT] [--seed N]     new random programs, run as C and as JavaScript
//   node tests/fuzz.js show SEED                   the program "make" writes for SEED
//   node tests/fuzz.js mangle [COUNT] [--seed N] FOLDER...
//                                                  programs from FOLDER (.rv, and ```rove in .md), changed at random
//
// "make" writes programs that should work (and some that stop on
// purpose, like a list position that isn't there), runs each natively
// and as JavaScript, and reports any difference.
//
// "mangle" breaks real programs a little (a character gone, a line
// moved, a word swapped) and only checks the compiler answers sensibly:
// an error report is fine, a crash isn't.
//
// Either way, a problem is one of: the compiler crashed (a Rust panic),
// the C compiler refused Rove's C, the JavaScript was broken, a program
// ran on with no end in sight, or C and JavaScript printed different
// things. Each is saved in tests/fuzz-found/ with how to see it again.

const { spawn } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");

const repo = path.resolve(__dirname, "..");
const rove = process.env.ROVE || path.join(repo, "target/release/rove");
const args = process.argv.slice(2);
const mode = args[0];
const count = Number(args[1]) || 200;
const seedAt = args.indexOf("--seed");
const firstSeed = seedAt >= 0 ? Number(args[seedAt + 1]) : Date.now() % 1000000;
const folders = args.slice(2).filter((a, i, all) => !a.startsWith("--") && all[i - 1] !== "--seed");
const found = path.join(__dirname, "fuzz-found");
const AT_ONCE = Math.max(1, os.cpus().length);

// ---- Random choices, the same again for the same seed ----

function randomFrom(seed) {
  let s = seed >>> 0;
  const next = () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const r = {
    next,
    int: (lo, hi) => lo + Math.floor(next() * (hi - lo + 1)),
    pick: (xs) => xs[Math.floor(next() * xs.length)],
    chance: (p) => next() < p,
  };
  return r;
}

// ---- make: random programs that should work ----

// A program is built with a list of the names in scope and their kinds:
// int, dec, text, bool, ints (a list of whole numbers), texts, dict
// (text to whole number), and fn (a function of one whole number).
function makeProgram(seed) {
  const r = randomFrom(seed);
  const lines = [];
  const scope = [];
  let names = 0;
  let functions = [];
  const uses = new Set();
  const fresh = (stem) => `${stem}${names++}`;
  const of = (kind) => scope.filter((v) => v.kind === kind);
  const WORDS = ["apple", "kiwi", "Rove", "fig", "a b c", "", "Ünïcødé", "x,y,z", "42", "3.5", "  pad  ", "😀 smile", "q\"uote", "tab\there"];

  function quote(t) {
    return '"' + t.replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\{/g, "\\{").replace(/\}/g, "\\}").replace(/\t/g, "\\t").replace(/\n/g, "\\n") + '"';
  }

  function int(d) {
    const vars = of("int");
    const c = r.int(0, d > 2 ? 2 : 11);
    if (c <= 1 || d > 3) {
      if (vars.length && r.chance(0.6)) return r.pick(vars).name;
      // Now and then a number near where JavaScript's plain numbers stop
      // being exact (2^53), or near the most a whole number holds (2^63).
      if (r.chance(0.15)) return r.pick(["9007199254740991", "9007199254740990", "4503599627370496", "94906265", "3037000499", "4611686018427387904", "9223372036854775807", "2147483648"]);
      return String(r.int(-20, 99));
    }
    switch (c) {
      case 2: return `${int(d + 1)} ${r.pick(["+", "-", "*"])} ${int(d + 1)}`;
      case 3: return `(${int(d + 1)} ${r.pick(["+", "-", "*", "%"])} ${r.int(1, 9)})`;
      case 4: return `${ints(d + 1)}.length`;
      case 5: return `sum(${ints(d + 1)})`;
      case 6: return `${text(d + 1)}.length`;
      case 7: if (r.chance(0.6)) return r.chance(0.5)
        ? `(if ${bool(d + 1)}: ${int(d + 1)} else: ${int(d + 1)})`
        : `({"k": ${int(d + 1)}}.get(${text(d + 1)}, nothing) or else ${int(d + 1)})`;
        return `${r.pick(["min", "max"])}(${ints(d + 1)})`;
      case 8: return `round(${dec(d + 1)})`;
      case 9: {
        const fs = functions.filter((f) => f.back === "int");
        if (fs.length) return `${r.pick(fs).name}(${int(d + 1)})`;
        return String(r.int(0, 9));
      }
      case 10: uses.add("math"); return `math.${r.pick(["floor", "ceil"])}(${dec(d + 1)})`;
      default: return `${ints(d + 1)}[${r.int(0, 3)}]`;
    }
  }

  function dec(d) {
    const c = r.int(0, d > 2 ? 1 : 8);
    switch (c) {
      case 0: return r.pick(["0.5", "2.25", "3.14159", "1000.0", "0.1", "-7.75", "100.0", "0.0000001", "123456789.125", "2.0", "-0.0", "9007199254740992.0", "0.0"]);
      case 1: return of("dec").length ? r.pick(of("dec")).name : "1.5";
      case 2: return `${int(d + 1)} / ${r.pick(["2", "3", "7", "4", "0.5"])}`;
      case 3: return `average(${ints(d + 1)})`;
      case 4: return `${dec(d + 1)} * ${dec(d + 1)}`;
      case 5: uses.add("math"); return `math.sqrt(${r.int(0, 200)})`;
      case 6: return `round(${dec(d + 1)}) <digits: ${r.int(0, 4)}>`;
      case 7: uses.add("math"); return `math.${r.pick(["sin", "cos"])}(${dec(d + 1)})`;
      default: return `${dec(d + 1)} - ${int(d + 1)}`;
    }
  }

  function text(d) {
    const c = r.int(0, d > 2 ? 1 : 12);
    switch (c) {
      case 0: return quote(r.pick(WORDS));
      case 1: return of("text").length ? r.pick(of("text")).name : quote(r.pick(WORDS));
      case 2: return `"${r.pick(["n", "got", "", "x="])} {${any(d + 1)}}"`;
      case 3: return `"{${dec(d + 1)} <digits: ${r.int(0, 3)}>}"`;
      case 4: return `"[{${int(d + 1)} <width: ${r.int(0, 6)}${r.chance(0.5) ? ", align: right" : ""}>}]"`;
      case 5: return `(${text(d + 1)} + ${text(d + 1)})`;
      case 6: return `${text(d + 1)}.${r.pick(["upper()", "lower()", "trim()"])}`;
      case 7: return `join(${texts(d + 1)})${r.chance(0.5) ? ` <with: ${quote(r.pick([" ", "-", ", ", ""]))}>` : ""}`;
      case 8: return `text(${any(d + 1)})`;
      case 9: return `${text(d + 1)}.replace(${quote(r.pick(["a", "i", " ", "Rove"]))}, ${quote(r.pick(["", "_", "AA"]))})`;
      case 10: return `${text(d + 1)}.slice(${r.int(0, 3)}, ${r.int(3, 8)})`;
      case 11: return `kind(${any(d + 1)})`;
      default: return `${text(d + 1)}.repeat(${r.int(0, 3)})`;
    }
  }

  function bool(d) {
    const c = r.int(0, d > 2 ? 1 : 7);
    switch (c) {
      case 0: return r.pick(["true", "false"]);
      case 1: return `${int(d + 1)} ${r.pick(["<", ">", "<=", ">=", "==", "!="])} ${int(d + 1)}`;
      case 2: return `${text(d + 1)} ${r.pick(["==", "!=", "<", ">"])} ${text(d + 1)}`;
      case 3: return `${bool(d + 1)} ${r.pick(["and", "or"])} ${bool(d + 1)}`;
      case 4: return `not ${bool(d + 1)}`;
      case 5: return `${ints(d + 1)}.contains(${int(d + 1)})`;
      case 6: return `${text(d + 1)}.${r.pick(["starts_with", "ends_with", "contains"])}(${quote(r.pick(["a", "R", " ", "o"]))})`;
      default: return `${dec(d + 1)} > ${dec(d + 1)}`;
    }
  }

  function ints(d) {
    const vars = of("ints");
    const c = r.int(0, d > 2 ? 1 : 9);
    switch (c) {
      case 0: return `[${Array.from({ length: r.int(0, 5) }, () => r.int(-9, 50)).join(", ")}]`;
      case 1: return vars.length ? r.pick(vars).name : "[3, 1, 2]";
      case 2: return `(${r.int(-3, 3)}...${r.int(-3, 8)})`;
      case 3: return `sort(${ints(d + 1)})${r.chance(0.5) ? " <order: high_first>" : ""}`;
      case 4: return `filter(${ints(d + 1)}, fn(x) = x ${r.pick([">", "<", "!="])} ${r.int(0, 10)})`;
      case 5: return `map(${ints(d + 1)}, fn(x) = x ${r.pick(["*", "+", "-", "%"])} ${r.int(1, 5)})`;
      case 6: return `take(${ints(d + 1)}, ${r.int(0, 4)})${r.chance(0.5) ? " <from: end>" : ""}`;
      case 7: return `(${ints(d + 1)} |> map(fn(n) = n * ${r.int(-2, 3)}) |> sort())`;
      case 8: return `(${texts(d + 1)} |> map(fn(t) = t.length))`;
      default: return `${ints(d + 1)}.slice(${r.int(0, 2)}, ${r.int(2, 6)})`;
    }
  }

  function texts(d) {
    const c = r.int(0, d > 2 ? 1 : 5);
    switch (c) {
      case 0: return `[${Array.from({ length: r.int(0, 4) }, () => quote(r.pick(WORDS))).join(", ")}]`;
      case 1: return of("texts").length ? r.pick(of("texts")).name : `["b", "a"]`;
      case 2: return `${text(d + 1)}.split(${quote(r.pick([" ", ",", "a"]))})`;
      case 3: return `sort(${texts(d + 1)}) <by: fn(t) = t.length>`;
      case 4: return `map(${ints(d + 1)}, fn(n) = "#{n}")`;
      default: return `${text(d + 1)}.words()`;
    }
  }

  function dict(d) {
    const vars = of("dict");
    if (vars.length && r.chance(0.6)) return r.pick(vars).name;
    const keys = [...new Set(Array.from({ length: r.int(0, 4) }, () => quote(r.pick(WORDS))))];
    return `{${keys.map((k) => `${k}: ${r.int(0, 9)}`).join(", ")}}`;
  }

  function any(d) {
    const k = r.pick(["int", "dec", "text", "bool", "ints", "texts", "dict"]);
    return { int, dec, text, bool, ints, texts, dict }[k](d);
  }

  const MAKERS = { int, dec, text, bool, ints, texts, dict };

  function block(indent, depth, loopy) {
    const pad = "    ".repeat(indent);
    const n = r.int(1, depth > 1 ? 2 : 5);
    const marks = scope.length;
    for (let i = 0; i < n; i++) statement(pad, indent, depth, loopy);
    scope.length = marks;
  }

  function statement(pad, indent, depth, loopy) {
    const c = r.int(0, depth > 2 ? 4 : indent === 0 ? 17 : 15);
    switch (c) {
      case 16: {
        const t = fresh("Thing");
        lines.push(`type ${t}:`, `    size: number`, `    label: text`, `    tags: list`);
        const v = fresh("thing");
        lines.push(`let ${v} = ${t}(${int(1)}, ${text(1)}, ${texts(1)})`);
        lines.push(`print(${v}, ${v}.size, ${v}.label.length, kind(${v}), ${v} == ${t}(${v}.size, ${v}.label, ${v}.tags))`);
        lines.push(`let ${v}s = sort([${v}, ${t}(${int(1)}, "b", []), ${t}(${int(1)}, "a", [])]) <by: fn(x) = x.size>`);
        lines.push(`print(map(${v}s, fn(x) = x.label))`);
        return;
      }
      case 17: {
        const f = fresh("safe");
        lines.push(`fn ${f}(n):`, `    if n < ${r.int(-3, 3)}:`, `        return err("too small: {n}")`, `    return ok(n * ${r.int(1, 4)})`);
        lines.push(`fn ${f}_twice(n):`, `    let once = ${f}(n)?`, `    return ${f}(once - ${r.int(0, 9)})`);
        lines.push(`print(${f}(${int(1)}), ${f}_twice(${int(1)}), ${f}_twice(${r.int(-5, 5)}))`);
        lines.push(`match ${f}_twice(${int(1)}):`, `    ok(v) => print("worked", v)`, `    err(why) => print("failed:", why)`);
        return;
      }
      case 0: case 1: {
        const kind = r.pick(Object.keys(MAKERS));
        const name = fresh(kind === "ints" || kind === "texts" ? "list" : kind);
        const changes = r.chance(0.5);
        lines.push(`${pad}${changes ? "var" : "let"} ${name} = ${MAKERS[kind](0)}`);
        scope.push({ name, kind, changes });
        return;
      }
      case 2: case 3:
        lines.push(`${pad}print(${any(0)})`);
        return;
      case 4: {
        const vs = scope.filter((v) => v.changes && (v.kind === "int" || v.kind === "text" || v.kind === "ints"));
        if (!vs.length) return lines.push(`${pad}print(${int(0)})`);
        const v = r.pick(vs);
        if (v.kind === "int") lines.push(`${pad}${v.name} ${r.pick(["+=", "-=", "*="])} ${r.int(-3, 7)}`);
        else if (v.kind === "text") lines.push(`${pad}${v.name} += ${text(1)}`);
        else lines.push(`${pad}${v.name}.add(${int(1)})`);
        return;
      }
      case 5: case 6:
        lines.push(`${pad}if ${bool(0)}:`);
        block(indent + 1, depth + 1, loopy);
        if (r.chance(0.3)) {
          lines.push(`${pad}else if ${bool(0)}:`);
          block(indent + 1, depth + 1, loopy);
        }
        if (r.chance(0.5)) {
          lines.push(`${pad}else:`);
          block(indent + 1, depth + 1, loopy);
        }
        return;
      case 7: {
        const name = fresh("i");
        lines.push(`${pad}for ${name} in ${r.chance(0.5) ? ints(1) : `${r.int(0, 3)}...${r.int(0, 6)}`}:`);
        scope.push({ name, kind: "int", changes: false });
        block(indent + 1, depth + 1, true);
        scope.pop();
        return;
      }
      case 8: {
        const name = fresh("w");
        lines.push(`${pad}for ${name} in ${texts(1)}:`);
        scope.push({ name, kind: "text", changes: false });
        block(indent + 1, depth + 1, true);
        scope.pop();
        return;
      }
      case 9: {
        const name = fresh("k");
        lines.push(`${pad}var ${name} = 0`);
        lines.push(`${pad}while ${name} < ${r.int(0, 5)}:`);
        lines.push(`${pad}    ${name} += 1`);
        scope.push({ name, kind: "int", changes: false });
        block(indent + 1, depth + 1, true);
        scope.pop();
        return;
      }
      case 10:
        if (loopy && r.chance(0.5)) return lines.push(`${pad}if ${bool(1)}:\n${pad}    ${r.pick(["break", "continue"])}`);
        return lines.push(`${pad}print(${text(0)}) <end: ${r.pick(["space", "nothing", "new_line"])}>`);
      case 11: {
        const v = r.pick(["int", "text"]);
        lines.push(`${pad}match ${v === "int" ? int(1) : text(1)}:`);
        const cases = [...new Set(Array.from({ length: r.int(1, 3) }, () => (v === "int" ? String(r.int(-2, 5)) : quote(r.pick(WORDS)))))];
        cases.forEach((c, i) => lines.push(`${pad}    ${c} => print(${quote("case " + i)})`));
        lines.push(`${pad}    _ => print("other")`);
        return;
      }
      case 12: {
        const d = dict(1);
        const name = fresh("dict");
        lines.push(`${pad}var ${name} = ${d}`);
        lines.push(`${pad}${name}[${text(2)}] = ${int(2)}`);
        lines.push(`${pad}print(${name}, ${name}.keys(), ${name}.get(${quote(r.pick(WORDS))}, -1))`);
        scope.push({ name, kind: "dict", changes: true });
        return;
      }
      case 13:
        lines.push(`${pad}print(attempt(fn() = ${any(1)}))`);
        return;
      case 14:
        lines.push(`${pad}print(${dec(0)}, ${int(0)}, ${bool(0)})`);
        return;
      default:
        lines.push(`${pad}print(${texts(0)}, ${ints(0)})`);
    }
  }

  // Some functions first, for the rest to call.
  for (let i = 0; i < r.int(0, 3); i++) {
    const name = fresh("f");
    const marks = scope.length;
    scope.push({ name: "n", kind: "int", changes: false });
    if (r.chance(0.5)) {
      lines.push(`fn ${name}(n) = ${int(1)}`);
    } else {
      lines.push(`fn ${name}(n, step = ${r.int(1, 3)}) <style: plain | loud = plain>:`);
      scope.push({ name: "step", kind: "int", changes: false });
      lines.push(`    if settings.style == "loud":`);
      lines.push(`        print("loud {n}")`);
      lines.push(`    if n > ${r.int(0, 5)}:`);
      lines.push(`        return n - step`);
      lines.push(`    return ${int(1)}`);
    }
    scope.length = marks;
    functions.push({ name, back: "int" });
  }
  for (let i = 0; i < r.int(3, 12); i++) statement("", 0, 0, false);
  for (const f of functions) lines.push(`print(${f.name}(${r.int(-2, 8)}))`);
  return [...[...uses].map((u) => `use ${u}`), ...lines].join("\n") + "\n";
}

// ---- mangle: real programs, broken a little ----

function corpus() {
  const all = [];
  const walk = (p) => {
    const st = fs.statSync(p);
    if (st.isDirectory()) for (const n of fs.readdirSync(p).sort()) walk(path.join(p, n));
    else if (/\.(rv|rove)$/.test(p)) all.push(fs.readFileSync(p, "utf8"));
    else if (p.endsWith(".md")) {
      const re = /^```rove([^\n]*)\n([\s\S]*?)^```\s*$/gm;
      const text = fs.readFileSync(p, "utf8");
      let m;
      while ((m = re.exec(text))) if (!/file=|needs=/.test(m[1])) all.push(m[2]);
    }
  };
  for (const f of folders) walk(f);
  return all;
}

const TOKENS = ["(", ")", "[", "]", "{", "}", ":", ",", ".", "=", "==", "+", "-", "*", "/", "%", "<", ">", "|>", "=>", "?",
  "...", "\"", "'", "#", "\\", "\n", "    ", " ", "fn", "let", "var", "if", "else", "for", "in", "while", "match", "type", "return",
  "break", "continue", "and", "or", "not", "true", "false", "nothing", "settings", "it", "use", "test", "expect", "pretend", "spawn", "await", "await first(", "needs", "promises", "c", "0",
  "1.5", "999999999999999999999", "-", "<order: high_first>", "<digits: 2>", "_", "x", "print", "sort", "ok", "err", "attempt",
  "<setup>", "using", "as", "\t", "\r", "é", "😀", "\u0000"];

function mangle(source, seed) {
  const r = randomFrom(seed);
  let s = source;
  for (let i = 0, n = r.int(1, 4); i < n; i++) {
    const lines = s.split("\n");
    const at = r.int(0, Math.max(0, s.length - 1));
    switch (r.int(0, 7)) {
      case 0: s = s.slice(0, at) + s.slice(at + r.int(1, 3)); break; // a few characters gone
      case 1: s = s.slice(0, at) + r.pick(TOKENS) + s.slice(at); break; // something added
      case 2: { // a line moved
        const a = r.int(0, lines.length - 1);
        const [line] = lines.splice(a, 1);
        lines.splice(r.int(0, lines.length), 0, line);
        s = lines.join("\n");
        break;
      }
      case 3: { // a line twice
        const a = r.int(0, lines.length - 1);
        lines.splice(a, 0, lines[a]);
        s = lines.join("\n");
        break;
      }
      case 4: { // indent changed
        const a = r.int(0, lines.length - 1);
        lines[a] = r.chance(0.5) ? "    " + lines[a] : lines[a].replace(/^ {1,4}/, "");
        s = lines.join("\n");
        break;
      }
      case 5: { // one word for another
        const words = s.match(/[A-Za-z_]\w*/g) || ["x"];
        s = s.replace(r.pick(words), r.pick(words));
        break;
      }
      case 6: { // a number changed
        s = s.replace(/\d+/, String(r.pick([0, -1, 2 ** 31, 2 ** 53, "9223372036854775807", "9223372036854775808", 1e308, "0.0"])));
        break;
      }
      default: s = s.slice(0, at); // cut short
    }
  }
  return s;
}

// ---- Running ----

function run(cmd, cmdArgs, cwd, limit) {
  return new Promise((done) => {
    const child = spawn(cmd, cmdArgs, { cwd, stdio: ["pipe", "pipe", "pipe"] });
    // Bytes, put together at the end (a character can be split between
    // two pieces), and at most a megabyte of them, cut the same way
    // whichever way the program ran.
    const pieces = [];
    let size = 0;
    let timedOut = false;
    const keep = (d) => {
      if (size < 1e6) pieces.push(d);
      size += d.length;
    };
    child.stdout.on("data", keep);
    child.stderr.on("data", keep);
    child.stdin.on("error", () => {});
    child.stdin.end("");
    const timer = setTimeout(() => { timedOut = true; child.kill("SIGKILL"); }, limit);
    child.on("close", (code, signal) => {
      clearTimeout(timer);
      const text = Buffer.concat(pieces).subarray(0, 1e6).toString("utf8");
      done({ text, code, signal, timedOut });
    });
  });
}

// What went wrong, or null if nothing did.
function trouble(r, how) {
  if (r.timedOut) return `${how}: ran on with no end`;
  if (/panicked at|RUST_BACKTRACE/.test(r.text)) return `${how}: the compiler crashed`;
  if (/bug in Rove/.test(r.text)) return `${how}: ${r.text.includes("C compiler") ? "the C compiler refused Rove's C" : "Rove said it has a bug"}`;
  if (/^(SyntaxError|TypeError|ReferenceError|RangeError)|\n\s*at .*\.cjs:\d+|Node\.js v\d/m.test(r.text)) return `${how}: the JavaScript broke`;
  if (r.signal) return `${how}: killed by ${r.signal}`;
  return null;
}

let problems = 0;
function save(kind, seed, source, why, detail) {
  problems++;
  fs.mkdirSync(found, { recursive: true });
  const file = path.join(found, `${kind}-${seed}.rv`);
  fs.writeFileSync(file, source);
  fs.writeFileSync(file.replace(/\.rv$/, ".txt"), `${why}\n\nnode tests/fuzz.js ${kind} 1 --seed ${seed}\n\n${detail}\n`);
  console.log(`✗ ${why}: ${path.relative(repo, file)}`);
}

// Rust's crash reports and C's crashes say where; the two ways should
// otherwise print the same thing, byte for byte.
async function tryMade(seed) {
  const source = makeProgram(seed);
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "rove-fuzz-"));
  try {
    fs.writeFileSync(path.join(dir, "main.rv"), source);
    // A random program can double a text in a loop until it needs more
    // memory than the computer has. The C side gets 4 GB, so it stops
    // with Rove's own report instead of being killed; JavaScript hits its
    // own, smaller limit on text first. Both stopping that way is fine.
    // (Not under AddressSanitizer, which sets ASAN_OPTIONS and needs far
    // more address space than that just to start.)
    const c = process.env.ASAN_OPTIONS
      ? await run(rove, ["run", "main.rv"], dir, 20000)
      : await run("/bin/sh", ["-c", 'ulimit -v 4194304; exec "$0" "$@"', rove, "run", "main.rv"], dir, 20000);
    const js = await run(rove, ["run", "--js", "main.rv"], dir, 20000);
    const outOfMemory = (r) => r.text.trimEnd().endsWith("Stopped: the computer ran out of memory.");
    if (outOfMemory(c) && outOfMemory(js)) return "too big";
    const bad = trouble(c, "C") || trouble(js, "JavaScript");
    if (bad) return save("make", seed, source, bad, `--- C\n${c.text}\n--- JavaScript\n${js.text}`);
    if (c.text !== js.text || (c.code === 0) !== (js.code === 0))
      return save("make", seed, source, "C and JavaScript differ", `--- C (exit ${c.code})\n${c.text}\n--- JavaScript (exit ${js.code})\n${js.text}`);
    return c.code === 0 ? "ran" : "stopped";
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

async function tryMangled(seed, programs) {
  const r = randomFrom(seed);
  const source = mangle(r.pick(programs), seed);
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "rove-fuzz-"));
  try {
    fs.writeFileSync(path.join(dir, "main.rv"), source);
    const js = await run(rove, ["js", "main.rv"], dir, 20000);
    let bad = trouble(js, "rove js");
    if (!bad && js.code === 0) {
      // It compiled: the JavaScript must at least parse, and C must build.
      fs.writeFileSync(path.join(dir, "main.cjs"), js.text);
      const check = await run(process.execPath, ["--check", "main.cjs"], dir, 20000);
      if (check.code !== 0) bad = "rove js: the JavaScript doesn't parse";
      if (!bad) bad = trouble(await run(rove, ["build", "main.rv", "-o", "main"], dir, 60000), "rove build");
      // Programs that don't reach outside themselves must also print the
      // same both ways.
      if (!bad && fs.existsSync(path.join(dir, "main")) && !/\buse (random|time|system|files|net|js|process|c)\b|^\s*c fn\b|\.slice_bytes\(/m.test(source)) {
        const c = await run(path.join(dir, "main"), [], dir, 10000);
        const j = await run(process.execPath, ["main.cjs"], dir, 10000);
        if (c.timedOut && j.timedOut) return "ran on";
        bad = trouble(c, "C") || trouble(j, "JavaScript");
        if (!bad && (c.text !== j.text || (c.code === 0) !== (j.code === 0)))
          return save("mangle", seed, source, "C and JavaScript differ", `--- C (exit ${c.code})\n${c.text}\n--- JavaScript (exit ${j.code})\n${j.text}`);
      }
    } else if (!bad && !/^(Error|Stopped)/m.test(js.text)) {
      bad = "rove js: failed without an error report";
    }
    if (bad) return save("mangle", seed, source, bad, js.text.slice(0, 4000));
    return js.code === 0 ? "compiled" : "refused";
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

(async () => {
  if (mode === "show") {
    // node tests/fuzz.js show SEED: the program "make" writes for that seed.
    process.stdout.write(makeProgram(Number(args[1])));
    return;
  }
  if (mode !== "make" && mode !== "mangle") {
    console.log("Usage: node tests/fuzz.js make [COUNT] [--seed N], or node tests/fuzz.js mangle [COUNT] [--seed N] FOLDER...");
    process.exit(2);
  }
  const programs = mode === "mangle" ? corpus() : null;
  if (programs && !programs.length) {
    console.log("mangle needs folders with Rove programs in them");
    process.exit(2);
  }
  const tally = {};
  let next = 0;
  const worker = async () => {
    while (next < count) {
      const seed = firstSeed + next++;
      const how = mode === "make" ? await tryMade(seed) : await tryMangled(seed, programs);
      if (typeof how === "string") tally[how] = (tally[how] || 0) + 1;
    }
  };
  await Promise.all(Array.from({ length: AT_ONCE }, worker));
  console.log(`${count} programs from seed ${firstSeed}: ${JSON.stringify(tally)}, ${problems} problems`);
  process.exit(problems ? 1 : 0);
})();
