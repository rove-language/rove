// Whether lines of sums on decimals give the same answers both ways.
//
//   node tests/straight.js [COUNT] [--seed N]
//
// Such lines are written twice in the C: with plain C numbers for when
// every value is of the right kind, and the way everything else is written
// (see translator/src/straight.rs). This makes programs full of them, with
// values of every kind, and builds each one twice: as it is, and with
// RV_QUICK=0, which always goes the ordinary way. Both have to print the
// same, and here a number is printed with its kind and every bit of it.
//
// The JavaScript does the same (translator/src/js_straight.rs), so that is
// run both ways too.

const { spawnSync } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");

const repo = path.resolve(__dirname, "..");
const rove = process.env.ROVE || path.join(repo, "target/release/rove");
const args = process.argv.slice(2);
const count = Number(args[0]) || 40;
const seedAt = args.indexOf("--seed");
const firstSeed = seedAt >= 0 ? Number(args[seedAt + 1]) : Date.now() % 1000000;

let state = 0;
function random() {
  state = (state + 0x6d2b79f5) >>> 0;
  let t = Math.imul(state ^ (state >>> 15), state | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
const below = (n) => Math.floor(random() * n);
const pick = (list) => list[below(list.length)];

const DECIMALS = ["1.5", "0.0", "-0.0", "-2.25", "1e300", "0.1", "3.0", "-1e-300", "4.0"];
const WHOLES = ["0", "1", "-3", "7", "4000000000", "9007199254740993", "2"];
const OTHERS = ['"a"', "nothing", "true", "[1]", "Spot(1.5, 2, 0.5, 1)"];
// Half the calls get nearly only decimals, which is when the quick way is taken.
let usual = 0.6;
const value = () => pick(random() < usual ? DECIMALS : random() < 0.9 ? WHOLES : OTHERS);

const CHANGES = ["=", "+=", "-=", "*=", "/="];
const fields = ["x", "y", "size", "note"];

// A sum over the names there are.
function sum(names, deep) {
  if (deep === 0 || random() < 0.15) {
    const r = random();
    if (r < 0.4) return `${pick(["p", "q"])}.${pick(fields)}`;
    if (r < 0.85) return pick(names);
    return random() < 0.5 ? pick(["0.5", "2.0", "0.0"]) : pick(["2", "3", "0"]);
  }
  const r = random();
  if (r < 0.08) return `math.${pick(["sqrt", "sin", "cos", "tan"])}(${sum(names, deep - 1)})`;
  if (r < 0.14) return `-(${sum(names, deep - 1)})`;
  const right = sum(names, deep - 1);
  // The checker sees a plain / 0 for itself.
  const operator = pick(["+", "-", "*", "*", "+", /^[0.]+$/.test(right) ? "*" : "/"]);
  return `(${sum(names, deep - 1)} ${operator} ${right})`;
}

function makeFunction(n) {
  const names = ["a", "b", "total", "fixed"];
  const own = [];
  const lines = [];
  for (let i = 0; i < 3 + below(7); i++) {
    const r = random();
    if (r < 0.45) {
      const name = `n${i}`;
      const can = random() < 0.5;
      lines.push(`${can ? "var" : "let"} ${name} = ${sum(names, 2)}`);
      names.push(name);
      if (can) own.push(name);
    } else if (r < 0.75) {
      lines.push(`${pick(["p", "q"])}.${pick(fields)} ${pick(CHANGES)} (${sum(names, 1)} + ${sum(names, 1)})`);
    } else {
      lines.push(`${pick([...own, "total"])} ${pick(CHANGES)} (${sum(names, 1)} - ${sum(names, 1)})`);
    }
  }
  lines.push(`return [${names.join(", ")}]`);
  return `fn f${n}(p, q, a, b):\n${lines.map((l) => `    ${l}\n`).join("")}`;
}

function makeProgram(seed) {
  state = seed;
  let text = `use math

type Spot:
    x
    y: number
    size
    note
    mark = 0

var total = 0.5
let fixed = ${pick(["1.5", "2", "-0.0"])}

fn held(p) = [p.x, p.y, p.size, p.note]

`;
  const spot = () =>
    random() < 0.9
      ? `Spot(${value()}, ${pick(random() < usual ? DECIMALS : WHOLES)}, ${value()}, ${value()})`
      : `{"x": ${value()}, "y": ${value()}, "size": ${value()}, "note": ${value()}}`;
  for (let n = 0; n < 12; n++) {
    text += makeFunction(n) + "\n";
    for (let i = 0; i < 6; i++) {
      usual = random() < 0.5 ? 0.97 : 0.6;
      const same = random() < 0.2;
      text += `var p${n}_${i} = ${spot()}\n`;
      if (!same) text += `var q${n}_${i} = ${spot()}\n`;
      const p = `p${n}_${i}`;
      const q = same ? p : `q${n}_${i}`;
      text += `total = ${pick(["0.5", "1", "0.0"])}\n`;
      text += `print(attempt(fn() = f${n}(${p}, ${q}, ${value()}, ${value()})), total)\n`;
      text += `print(held(${p}), held(${q}))\n`;
    }
    text += "\n";
  }
  return text;
}

const folder = fs.mkdtempSync(path.join(os.tmpdir(), "rove-straight-"));
let problems = 0;
let skipped = 0;
let written = 0;
let quickly = 0;
for (let seed = firstSeed; seed < firstSeed + count; seed++) {
  const file = path.join(folder, "lines.rv");
  fs.writeFileSync(file, makeProgram(seed));
  const made = spawnSync(rove, ["c", file], { encoding: "utf8", maxBuffer: 1 << 28 });
  if (made.status !== 0) {
    skipped++;
    if (process.env.SHOW) console.log(made.stderr || made.stdout);
    continue;
  }
  const shows = "case RV_DECIMAL: rv_show_number(v, b); break;";
  if (!made.stdout.includes(shows)) throw new Error("the runtime shows decimals some other way now");
  const exact = `case RV_DECIMAL: { char t[64]; snprintf(t, sizeof t, "decimal %a", v.as.d == v.as.d ? v.as.d : 0.0 / 0.0); rv_buf_cstr(b, t[8] == '-' && v.as.d != v.as.d ? "decimal nan" : t); } break;`;
  // Counts how often the quick way is taken.
  const counted = made.stdout
    .replace(shows, exact)
    .replace(/if \(RV_LIKELY\((RV_QUICK .*)\)\) \{\n/g, (_, test) => {
      written++;
      return `if (RV_LIKELY(${test})) {\nrv_quick_times++;\n`;
    })
    .replace("/* Whether lines of sums", "static long rv_quick_times;\n/* Whether lines of sums")
    .replace("int main(", "__attribute__((destructor)) static void rv_say(void) { fprintf(stderr, \"%ld\", rv_quick_times); }\nint main(");
  fs.writeFileSync(path.join(folder, "lines.c"), counted);
  const answers = ["1", "0"].map((quick) => {
    const program = path.join(folder, `lines${quick}`);
    const flags = ["-O1", "-w", "-std=gnu11", "-ffp-contract=off", `-DRV_QUICK=${quick}`];
    const built = spawnSync("gcc", [...flags, "lines.c", "-o", program, "-lm", "-lpthread", "-ldl"], { cwd: folder, encoding: "utf8" });
    if (built.status !== 0) return `gcc refused it: ${built.stderr}`;
    const ran = spawnSync(program, [], { encoding: "utf8", timeout: 20000 });
    if (quick === "1") quickly += Number(/\d+$/.exec(ran.stderr)?.[0] ?? 0);
    return ran.stdout + ran.stderr.replace(/\d+$/, "") + ran.status;
  });
  // In JavaScript nothing counts as a plain number in the ordinary way.
  const script = spawnSync(rove, ["js", file], { encoding: "utf8", maxBuffer: 1 << 28 });
  const quickTests = [/const rv_quick = .*;/, /const rv_is_dec = .*;/];
  if (!quickTests.every((t) => t.test(script.stdout))) throw new Error("the JavaScript tests numbers some other way now");
  const bits = `function rv_show_number(v) {
    const exact = typeof v === "bigint" ? NaN : rv_as_double(v);
    if (v instanceof RvDec || (typeof v === "number" && !Number.isInteger(v)) || Object.is(v, -0)) return "decimal " + (exact === exact ? Buffer.from(new Float64Array([exact]).buffer).toString("hex") : "nan");`;
  const inScript = [true, false].map((quick) => {
    let code = script.stdout.replace("function rv_show_number(v) {", bits);
    if (!quick) code = code.replace(quickTests[0], "const rv_quick = (v) => false;").replace(quickTests[1], "const rv_is_dec = (v) => false;");
    const program = path.join(folder, "lines.js");
    fs.writeFileSync(program, code);
    const ran = spawnSync("node", [program], { encoding: "utf8", timeout: 20000 });
    return ran.stdout + ran.stderr + ran.status;
  });
  if (!inScript[0].includes("decimal ")) throw new Error(`the JavaScript printed no decimals: ${inScript[0].slice(0, 400)}`);
  if (inScript[0] !== inScript[1]) answers.splice(0, 2, ...inScript);
  if (answers[0] !== answers[1]) {
    problems++;
    const kept = path.join(os.tmpdir(), `straight-${seed}.rv`);
    fs.copyFileSync(file, kept);
    const [one, two] = answers.map((a) => a.split("\n"));
    const at = one.findIndex((line, i) => line !== two[i]);
    console.log(`seed ${seed} (${kept}), line ${at + 1} of what it prints:\n  quick:    ${one[at]}\n  ordinary: ${two[at]}`);
  }
}
fs.rmSync(folder, { recursive: true, force: true });
console.log(`${count - skipped} programs, ${written} runs of lines, done the quick way ${quickly} times: ${problems} different (${skipped} not built)`);
process.exit(problems > 0 || written === 0 || quickly === 0 ? 1 : 0);
