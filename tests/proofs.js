// Does `rove check` prove only what's true?
//
//   node tests/proofs.js [how many files] [--seed N]
//
// Writes files of made-up functions that need and promise things, asks
// `rove check` about them, and then runs what it said:
//
// - a function that keeps its promises "whatever whole numbers it's given"
//   is called with many, and none may break one;
// - values that are shown to break a promise, or what a call needs, are
//   tried, and have to.
//
// With target/selfhost-check built, it also has to say exactly the same.
// The seed is printed, so a file that goes wrong can be made again.
const { spawnSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

const root = path.join(__dirname, '..');
const rove = path.join(root, 'target/release/rove');
const twin = path.join(root, 'target/selfhost-check');
const args = process.argv.slice(2);
const at = args.indexOf('--seed');
let seed = at >= 0 ? Number(args.splice(at, 2)[1]) : Math.floor(Math.random() * 1e6);
const files = Number(args[0] || 40);
const first = seed;

function maker(start) {
  let s = start >>> 0;
  const chance = () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const between = (a, b) => a + Math.floor(chance() * (b - a + 1));
  const pick = list => list[between(0, list.length - 1)];
  return { chance, between, pick };
}

function makeFile(start) {
  const { chance, between, pick } = maker(start);
  const made = [];
  let names = 0;

  function number(vars, deep = 0) {
    const r = chance();
    if (deep > 2 || r < 0.3) return pick(vars);
    const inner = () => number(vars, deep + 1);
    if (r < 0.45) return String(chance() < 0.9 ? between(-4, 6) : between(-60, 60));
    if (r < 0.62) return `(${inner()} + ${inner()})`;
    if (r < 0.75) return `(${inner()} - ${inner()})`;
    if (r < 0.8) return `(${inner()} * ${inner()})`;
    if (r < 0.86) return `(${inner()} % ${pick(['2', '3', '-3', String(between(1, 9)), pick(vars)])})`;
    if (r < 0.9) return `${pick(['max', 'min'])}([${inner()}, ${inner()}])`;
    if (r < 0.92) return `math.abs(${inner()})`;
    if (r < 0.94) return `(-${pick(vars)})`;
    if (r < 0.95) {
      const v = pick(vars);
      return `((${v} - ${v} % 2) / 2)`;
    }
    if (r < 0.955) return `(${inner()} / ${between(1, 3)})`;
    if (r < 0.98) {
      const by = pick([String(between(1, 7)), '-2', pick(vars), `(${pick(vars)} + ${between(0, 3)})`]);
      return `math.${pick(['floor', 'ceil'])}(${inner()} / ${by})`;
    }
    if (made.length === 0) return pick(vars);
    const f = pick(made);
    return `${f.name}(${Array.from({ length: f.takes }, inner).join(', ')})`;
  }

  function condition(vars, deep = 0) {
    const r = chance();
    const inner = () => condition(vars, deep + 1);
    if (deep < 2 && r < 0.12) return `(${inner()} and ${inner()})`;
    if (deep < 2 && r < 0.24) return `(${inner()} or ${inner()})`;
    if (deep < 2 && r < 0.3) return `not (${inner()})`;
    return `${number(vars, 1)} ${pick(['<', '<=', '>', '>=', '==', '!='])} ${number(vars, 1)}`;
  }

  function block(outer, outerCanChange, indent, deep, inLoop) {
    const vars = [...outer];
    const canChange = [...outerCanChange];
    const pad = '    '.repeat(indent);
    const out = [];
    for (let left = between(1, 3); left > 0; left--) {
      const r = chance();
      if (r < 0.2) {
        const name = `v${names++}`;
        out.push(`${pad}var ${name} = ${number(vars)}`);
        vars.push(name);
        canChange.push(name);
      } else if (r < 0.45 && canChange.length > 0) {
        out.push(`${pad}${pick(canChange)} ${pick(['=', '+=', '-=', '*='])} ${number(vars, 1)}`);
      } else if (r < 0.62 && deep < 2) {
        out.push(`${pad}if ${condition(vars)}:`, ...block(vars, canChange, indent + 1, deep + 1, inLoop));
        if (chance() < 0.5) out.push(`${pad}else:`, ...block(vars, canChange, indent + 1, deep + 1, inLoop));
      } else if (r < 0.72 && deep < 2) {
        const name = `i${names++}`;
        out.push(`${pad}for ${name} in ${number(vars, 2)}...${number(vars, 2)}:`);
        out.push(...block([...vars, name], canChange, indent + 1, deep + 1, true));
      } else if (r < 0.8 && deep < 2) {
        const name = `w${names++}`;
        const also = chance() < 0.5 ? ` and ${condition([...vars, name], 2)}` : '';
        out.push(`${pad}var ${name} = ${number(vars, 2)}`);
        out.push(`${pad}while ${name} > ${between(-3, 3)}${also}:`, `${pad}    ${name} -= ${between(1, 3)}`);
        out.push(...block([...vars, name], canChange, indent + 1, deep + 1, true));
        vars.push(name);
      } else if (r < 0.85 && deep < 2) {
        out.push(`${pad}match ${pick(vars)}:`);
        const cases = [String(between(-2, 3)), `${between(-5, 0)}...${between(1, 6)}`, '4 | 5'];
        cases.splice(between(0, 2), 1);
        cases.push(chance() < 0.6 ? '_' : `z if z > ${between(-3, 3)}`);
        for (const one of cases) {
          out.push(`${pad}    ${one} =>`, ...block(vars, canChange, indent + 2, deep + 1, inLoop));
        }
      } else if (r < 0.9) {
        out.push(`${pad}return ${number(vars)}`);
        break;
      } else if (r < 0.95 && inLoop) {
        out.push(`${pad}if ${condition(vars)}:`, `${pad}    ${pick(['break', 'continue'])}`);
      } else if (r < 0.97) {
        out.push(`${pad}if ${condition(vars)}:`, `${pad}    return err("no")`);
      }
    }
    return out.length > 0 ? out : [`${pad}print("")`];
  }

  const source = ['use math'];
  for (let i = 0; i < 14; i++) {
    const params = ['a', 'b'].slice(0, between(1, 2));
    const lines = [`fn f${i}(${params.join(', ')}):`];
    if (chance() < 0.45) lines.push(`    needs ${condition(params, 1)}`);
    if (chance() < 0.8) {
      for (let n = between(1, 2); n > 0; n--) {
        const compare = pick(['>=', '<=', '>', '<', '!=', '==']);
        lines.push(
          `    promises ${pick([
            `result ${compare} ${pick([...params, '0', '1', '-1'])}`,
            condition([...params, 'result', 'result'], 1),
            `result >= ${pick(params)}`,
            'result >= 0',
          ])}`,
        );
      }
    }
    lines.push(...block(params, [], 1, 0, false));
    if (lines[lines.length - 1].startsWith('    return')) lines.pop();
    const own = lines.map(l => /^    var (\w+) =/.exec(l)).filter(Boolean).map(m => m[1]);
    lines.push(`    return ${chance() < 0.6 ? number([...params, ...own], 1) : pick([...params, ...own])}`);
    source.push('', ...lines);
    made.push({ name: `f${i}`, takes: params.length });
  }
  return { source: source.join('\n') + '\n', made };
}

const run = (command, more) => spawnSync(command, more, { encoding: 'utf8', timeout: 120000, maxBuffer: 1 << 28 });
const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'rove-proofs-'));
const file = path.join(folder, 'made.rv');
const count = { files, proved: 0, broken: 0, calls: 0, refused: 0 };
let problems = 0;
function problem(start, what) {
  problems++;
  console.log(`seed ${start}: ${what}`);
}

for (let i = 0; i < files; i++) {
  const start = seed++;
  const { source, made } = makeFile(start);
  fs.writeFileSync(file, source);
  const said = run(rove, ['check', '--json', file]);
  let found;
  try {
    found = JSON.parse(said.stdout);
  } catch {
    problem(start, `rove check gave ${said.stdout}${said.stderr}`);
    continue;
  }
  if (fs.existsSync(twin)) {
    const [a, b] = [run(rove, ['check', file]), run(twin, [file])];
    if (a.stdout !== b.stdout || a.stderr !== b.stderr) problem(start, 'the two checkers say different things');
  }
  if (!found.ok) {
    count.refused++;
    continue;
  }
  const tries = ['fn told(name, why):', '    if "{why}".contains("promises"):', '        print("BROKEN {name} {why}")'];
  for (const name of found.proved) {
    count.proved++;
    if (made.find(f => f.name === name).takes === 1) {
      tries.push('for x in -25...25:', `    match attempt(fn() = ${name}(x)):`, `        err(why) => told("${name}", why)`, '        _ => nothing');
    } else {
      tries.push('for x in -9...9:', '    for y in -9...9:', `        match attempt(fn() = ${name}(x, y)):`, `            err(why) => told("${name}", why)`, '            _ => nothing');
    }
  }
  // What each example should stop with.
  const expected = [];
  for (const note of found.notes) {
    const isPromise = /^(f\d+) doesn't keep this promise when (.*): it gives back/.exec(note.message);
    const isCall = /^(f\d+) needs .*, which isn't so when (.*), so this call/.exec(note.message);
    const [, name, when] = isPromise || isCall || [];
    if (!name) continue;
    count[isPromise ? 'broken' : 'calls']++;
    const above = source.split('\n').slice(0, note.line).filter(l => /^fn f\d/.test(l)).pop();
    const called = isPromise ? name : /^fn (f\d+)/.exec(above)[1];
    const values = [...when.matchAll(/is (-?\d+)/g)].map(m => m[1]);
    tries.push('print("EXAMPLE")', `print(attempt(fn() = ${called}(${values.join(', ')})))`);
    expected.push(`err("${name} ${isPromise ? 'promises' : 'needs'} `);
  }
  fs.writeFileSync(file, source + tries.join('\n') + '\n');
  const ran = run(rove, ['run', file]);
  const lines = ran.stdout.split('\n').filter(Boolean);
  for (const line of lines) {
    const broke = /^BROKEN (f\d+) err\("(f\d+) /.exec(line);
    if (broke && broke[1] === broke[2]) {
      problem(start, `proved, but ${line}`);
      break;
    }
  }
  const got = lines.filter((_, at) => lines[at - 1] === 'EXAMPLE');
  if (got.length !== expected.length) problem(start, `it stopped early: ${ran.stderr}`);
  expected.forEach((want, at) => {
    if (got[at] && !got[at].startsWith(want)) problem(start, `expected ${want}...") and got ${got[at]}`);
  });
}
fs.rmSync(folder, { recursive: true });
console.log(`from seed ${first}: ${JSON.stringify(count)}, ${problems} problems`);
process.exit(problems > 0 ? 1 : 0);
