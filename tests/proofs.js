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
// Tests for any values are made too. One that passes "whatever it's given"
// may not stop either, so it's also run as a function that stops. Numbers too
// big for a whole number are left out of the proof, as docs/using/testing.md
// says, so stopping over one of those is fine.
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

// Functions every file has that keep their promises too.
const HELPERS = [
  { name: 'steady', takes: ['n'] },
  { name: 'same', takes: ['l'] },
  { name: 'grown', takes: ['l'] },
];

function makeFile(start) {
  const { chance, between, pick } = maker(start);
  const made = [];
  // Those that nothing calls.
  const others = [];
  let names = 0;
  // The lists that can be used where the next line goes: names, and
  // whether they were made with let.
  let lists = [];
  const listName = () => pick(lists).name;

  // A value for a function that takes a number or a list there.
  const handed = (takes, vars, deep) => (takes === 'n' ? number(vars, deep + 1) : list(vars, deep + 1));

  function list(vars, deep = 0) {
    const r = chance();
    const named = lists.length > 0;
    if (named && (deep > 1 || r < 0.5)) return listName();
    if (r < 0.65 || !named) return `[${Array.from({ length: between(0, 3) }, () => number(vars, 2)).join(', ')}]`;
    if (r < 0.75) return `(${list(vars, deep + 1)} + ${list(vars, deep + 1)})`;
    if (r < 0.8) return `map(${listName()}, fn(m) = m + 1)`;
    if (r < 0.85) return `filter(${listName()}, fn(m) = m > ${between(-2, 2)})`;
    if (r < 0.9) return `${listName()}.slice(${between(0, 2)}, ${between(0, 5)})`;
    const makers = made.filter(f => f.gives === 'l');
    if (makers.length === 0) return listName();
    const f = pick(makers);
    return `${f.name}(${f.takes.map(t => handed(t, vars, deep)).join(', ')})`;
  }

  // Where an item may be.
  const place = (vars, deep) => {
    const name = listName();
    return pick([String(between(-2, 2)), pick(vars), `${name}.length - ${between(0, 2)}`, number(vars, deep + 1)]);
  };

  function number(vars, deep = 0) {
    const r = chance();
    if (deep > 2 || r < 0.3) return pick(vars);
    const inner = () => number(vars, deep + 1);
    if (lists.length > 0 && chance() < 0.25) return `${listName()}.length`;
    if (lists.length > 0 && chance() < 0.15) return `${listName()}[${place(vars, deep)}]`;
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
    if (r < 0.96) {
      const by = pick([String(between(1, 7)), '-2', pick(vars), `(${pick(vars)} + ${between(0, 3)})`]);
      return `math.${pick(['floor', 'ceil'])}(${inner()} / ${by})`;
    }
    if (chance() < 0.3) return `(${pick(['maybe', 'risky', 'steady'])}(${inner()}) or else ${inner()})`;
    const givers = made.filter(f => f.gives === 'n');
    if (givers.length === 0) return pick(vars);
    const f = pick(givers);
    return `${f.name}(${f.takes.map(t => handed(t, vars, deep)).join(', ')})`;
  }

  // The lines of a function that shares lists between names, and its last:
  // how much longer one list is in the end than one was at the start.
  function shared() {
    let all = ['a', 'b'];
    let open = ['a', 'b'];
    // With only one list given, more is known.
    const alone = chance() < 0.7;
    const lines = [...(alone ? ['    var b = [1]'] : []), `    let start = ${pick(['a.length', 'b.length'])}`];
    const change = (pad, names) => {
      const name = pick(names);
      lines.push(`${pad}${pick([`${name}.add(1)`, `${name}.add(1)`, `${name}.add(1)`, `grow(${name})`, `grow(${name})`, `let _ = grown(${name})`, name < 'c' ? `${name}.add(1)` : `${name} += [1]`])}`);
    };
    for (let i = between(3, 7); i > 0; i--) {
      const r = chance();
      const from = pick(all);
      const name = `m${lines.length}`;
      if (r < 0.45) {
        const locked = chance() < 0.4;
        const value = pick([from, from, from, `same(${from})`, `same(${from})`, '[1]', `${from} + [1]`, `if a.length > 1: ${from} else: ${pick(all)}`]);
        lines.push(`    ${locked ? 'let' : 'var'} ${name} = ${value}`);
        all = [...all, name];
        if (!locked) open = [...open, name];
      } else if (r < 0.52 && open.length > 2) {
        // What was given has to keep its value.
        lines.push(`    ${pick(open.slice(2))} = ${from}`);
      } else if (r < 0.6) {
        lines.push(`    var ${name} = [${from}, [1]]`, `    ${name}[0].add(1)`);
      } else if (r < 0.7) {
        lines.push(`    for _ in ${pick([from, '1...2'])}:`);
        change('        ', open);
      } else {
        change('    ', open);
      }
    }
    return [alone, lines, `    return ${pick(all)}.length - start`];
  }

  function condition(vars, deep = 0) {
    const r = chance();
    const inner = () => condition(vars, deep + 1);
    if (deep < 2 && r < 0.12) return `(${inner()} and ${inner()})`;
    if (deep < 2 && r < 0.24) return `(${inner()} or ${inner()})`;
    if (deep < 2 && r < 0.3) return `not (${inner()})`;
    return `${number(vars, 1)} ${pick(['<', '<=', '>', '>=', '==', '!='])} ${number(vars, 1)}`;
  }

  function block(...given) {
    const before = lists;
    lists = [...lists];
    const out = blockLines(...given);
    lists = before;
    return out;
  }

  // A line that makes, changes, hands over or hides a list.
  function listLine(vars, pad) {
    const r = chance();
    const open = lists.filter(l => !l.locked);
    if (r < 0.35 || open.length === 0) {
      const locked = chance() < 0.3;
      const value = list(vars);
      const name = `l${names++}`;
      lists.push({ name, locked });
      return [`${pad}${locked ? 'let' : 'var'} ${name} = ${value}`];
    }
    const { name } = pick(open);
    if (r < 0.4) return [`${pad}${name}[${place(vars, 1)}] ${pick(['=', '=', '+='])} ${number(vars, 1)}`];
    if (r < 0.6) return [`${pad}${name}.add(${number(vars, 1)})`];
    if (r < 0.68) return [`${pad}if ${name}.length > ${between(0, 2)}:`, `${pad}    ${pick(['_ = NAME.pop()', 'NAME.remove(NAME[0])']).replaceAll('NAME', name)}`.replace('_ = ', 'let _ = ')];
    // What was given has to keep its value.
    if (r < 0.76 && name > 'c') return [`${pad}${name} ${pick(['=', '+='])} ${list(vars, 1)}`];
    if (r < 0.86) {
      // Something else holds it, and changes it there.
      const box = `box${names++}`;
      return [`${pad}var ${box} = [${name}, [1]]`, `${pad}${box}[${between(0, 1)}].add(${number(vars, 2)})`];
    }
    const f = pick(made.length > 0 ? made : [null]);
    if (!f) return [`${pad}${name}.add(0)`];
    return [`${pad}let _ = ${f.name}(${f.takes.map(t => handed(t, vars, 1)).join(', ')})`];
  }

  function blockLines(outer, outerCanChange, indent, deep, inLoop) {
    const vars = [...outer];
    const canChange = [...outerCanChange];
    const pad = '    '.repeat(indent);
    const out = [];
    for (let left = between(1, 3); left > 0; left--) {
      const r = chance();
      if (chance() < 0.25) {
        out.push(...listLine(vars, pad));
      } else if (lists.length > 0 && deep < 2 && chance() < 0.12) {
        const name = `x${names++}`;
        out.push(`${pad}for ${name} in ${list(vars, 1)}:`);
        out.push(...block([...vars, name], canChange, indent + 1, deep + 1, true));
      } else if (r < 0.2) {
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

  const source = [
    'use math', '',
    '# Each can give back nothing or an error, for `or else`.',
    'fn maybe(n):', '    if n > 1:', '        return n', '    return nothing', '',
    'fn risky(n):', '    if n > 0:', '        return err("no")', '    return n', '',
    'fn steady(n):', '    needs n > -20', '    promises result >= n', '    if n == 2:', '        return err("two")', '    return ok(n + 1)',
  ];

  // Short ones that share and change lists, each with several guesses of
  // how long one of them is in the end. At most one guess is right.
  source.push(
    '', 'fn same(xs: list):', '    promises result.length == xs.length', '    return xs',
    '', 'fn grow(xs: list):', '    xs.add(1)',
    '', 'fn grown(xs: list):', '    promises result == 1', '    xs.add(1)', '    return 1',
  );
  for (let i = 0; i < 8; i++) {
    const [alone, lines, tail] = shared();
    const [heads, takes] = alone ? ['a: list', ['l']] : ['a: list, b: list', ['l', 'l']];
    for (let more = -1; more <= 4; more++) {
      const name = `s${i}_${more + 1}`;
      source.push('', `fn ${name}(${heads}):`, `    promises result == ${more}`, ...lines, tail);
      if (more === 1) made.push({ name, takes, gives: 's' });
      else others.push({ name, takes });
    }
  }
  for (let i = 0; i < 14; i++) {
    const takes = Array.from({ length: between(1, 2) }, () => (chance() < 0.35 ? 'l' : 'n'));
    const numbers = ['a', 'b'].filter((_, at) => takes[at] === 'n');
    lists = ['a', 'b'].filter((_, at) => takes[at] === 'l').map(name => ({ name, locked: false }));
    const params = numbers.length > 0 ? numbers : [`${lists[0].name}.length`];
    const gives = chance() < 0.3 ? 'l' : 'n';
    const heads = takes.map((t, at) => 'ab'[at] + (t === 'l' ? ': list' : ''));
    const given = gives === 'l' ? 'result.length' : 'result';
    const lines = [`fn f${i}(${heads.join(', ')}):`];
    if (chance() < 0.45) lines.push(`    needs ${condition(params, 1)}`);
    if (chance() < 0.8) {
      for (let n = between(1, 2); n > 0; n--) {
        const compare = pick(['>=', '<=', '>', '<', '!=', '==']);
        lines.push(
          `    promises ${pick([
            `${given} ${compare} ${pick([...params, '0', '1', '-1'])}`,
            condition([...params, given, given], 1),
            `${given} ${pick(['>=', '==', '<='])} ${pick([...params, ...lists.map(l => `${l.name}.length`)])}`,
            `${given} >= 0`,
          ])}`,
        );
      }
    }
    // What it makes itself can be given back too.
    lines.push(...blockLines(params, [], 1, 0, false));
    if (lines[lines.length - 1].startsWith('    return')) lines.pop();
    const own = lines.map(l => /^    var (v\d+) =/.exec(l)).filter(Boolean).map(m => m[1]);
    if (gives === 'l') lines.push(`    return ${list([...params, ...own])}`);
    else lines.push(`    return ${chance() < 0.6 ? number([...params, ...own], 1) : pick([...params, ...own])}`);
    source.push('', ...lines);
    made.push({ name: `f${i}`, takes, gives });
  }
  const rules = [];
  for (let i = 0; i < 12; i++) {
    const takes = Array.from({ length: between(1, 2) }, () => (chance() < 0.25 ? 'l' : 'n'));
    const letters = ['a', 'b'].slice(0, takes.length);
    lists = letters.filter((_, at) => takes[at] === 'l').map(name => ({ name, locked: false }));
    const numbers = letters.filter((_, at) => takes[at] === 'n');
    const params = numbers.length > 0 ? numbers : [`${lists[0].name}.length`];
    const heads = letters.map((name, at) => name + (takes[at] === 'l' ? ': list' : pick(['', ': number']))).join(', ');
    const needs = chance() < 0.4 ? [condition(params, 1)] : [];
    let lines = [];
    if (chance() < 0.5) {
      const given = lists;
      do {
        lists = [...given];
        lines = blockLines(params, [], 1, 1, false);
      } while (lines.some(l => /return/.test(l)));
    }
    const own = lines.map(l => /^    var (v\d+) =/.exec(l)).filter(Boolean).map(m => m[1]);
    const vars = [...params, ...own];
    const expects = Array.from({ length: between(1, 2) }, () => {
      const [x, y] = [number(vars, 1), number(vars, 1)];
      const k = between(1, 5);
      return pick([
        `${x} == ${x}`, `max([${x}, ${y}]) >= ${x}`, `math.abs(${x}) >= ${between(0, 1)}`, `(${x} % ${k}) < ${k}`,
        `(${x} + ${y}) == (${y} + ${x})`, `(${x} * ${y}) == (${y} * ${x})`, `(${x} - ${y}) <= ${x}`,
        condition(vars, 1), condition(vars, 1),
      ]);
    });
    const [as, bs] = [needs.map(c => `    needs ${c}`), lines];
    source.push('', `test "it's r${i}" for any ${heads}:`, ...as, ...bs, ...expects.map(c => `    expect ${c}`));
    const run = [`fn r${i}(${heads}):`, ...as, ...bs, ...expects.map(c => `    if not (${c}):\n        stop("EXPECT")`)];
    rules.push({ name: `r${i}`, takes, run: run.join('\n') });
  }
  return { source: source.join('\n') + '\n', made: [...made, ...others], rules };
}

const run = (command, more) => spawnSync(command, more, { encoding: 'utf8', timeout: 120000, maxBuffer: 1 << 28 });
const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'rove-proofs-'));
const file = path.join(folder, 'made.rv');
const count = { files, proved: 0, broken: 0, calls: 0, places: 0, tests: 0, fails: 0, refused: 0 };
let problems = 0;
function problem(start, what) {
  problems++;
  console.log(`seed ${start}: ${what}`);
}

for (let i = 0; i < files; i++) {
  const start = seed++;
  const { source, made, rules } = makeFile(start);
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
  // What's sure to go wrong is a mistake, though the program can be built:
  // those are what's tried below.
  const shown = [...found.mistakes, ...found.notes];
  const SURE = /doesn't keep this promise|which isn't so when|there's no item at|^this (fails when|always fails)|so this (can stop|always stops)/;
  if (found.mistakes.some(m => !SURE.test(m.message))) {
    count.refused++;
    continue;
  }
  const tries = ['fn some(n):', '    var out = []', '    for i in 1...n:', '        out.add(i - 2)', '    return out', 'fn told(name, why):', '    if "{why}".contains("promises"):', '        print("BROKEN {name} {why}")', ...rules.map(f => f.run),
    'fn passed(name, why):', '    if not "{why}".starts_with("{name} needs") and not "{why}".contains("too big for a whole number"):', '        print("STUCK {name} {why}")'];
  for (const proved of found.proved) {
    const isTest = proved.startsWith('"');
    count[isTest ? 'tests' : 'proved']++;
    const name = proved.replace(/^"it's |"$/g, '');
    const look = isTest ? 'passed' : 'told';
    const { takes } = [...HELPERS, ...made, ...rules].find(f => f.name === name);
    const given = takes.map((t, at) => (t === 'n' ? 'xy'[at] : `some(${'xy'[at]})`));
    const range = (t, size) => (t === 'n' ? `-${size}...${size}` : '0...5');
    const call = (values, pad) => tries.push(`${pad}match attempt(fn() = ${values}):`, `${pad}    err(why) => ${look}("${name}", why)`, `${pad}    _ => nothing`);
    if (takes.length === 1) {
      tries.push(`for x in ${range(takes[0], 25)}:`);
      call(`${name}(${given[0]})`, '    ');
    } else {
      tries.push(`for x in ${range(takes[0], 9)}:`, `    for y in ${range(takes[1], 9)}:`);
      call(`${name}(${given.join(', ')})`, '        ');
      // The same list twice.
      if (takes.join('') === 'll') {
        tries.push(`fn twice_${name}(n):`, '    var one = some(n)', `    return ${name}(one, one)`, 'for x in 0...5:');
        call(`twice_${name}(x)`, '    ');
      }
    }
  }
  // What each example should stop with.
  const expected = [];
  for (const note of shown) {
    const isPromise = /^(\w+) doesn't keep this promise when (.*): it gives back/.exec(note.message);
    const isCall = /^(\w+) needs .*, which isn't so when (.*), so this call/.exec(note.message);
    const isPlace = /^(there's no item) at .* when (.*), so this can stop/.exec(note.message);
    const isFail = /^(this) (?:fails when (.*)|always fails)\.$/.exec(note.message);
    const [, name, when = ''] = isPromise || isCall || isPlace || isFail || [];
    if (!name) continue;
    count[isPromise ? 'broken' : isCall ? 'calls' : isFail ? 'fails' : 'places']++;
    const above = source.split('\n').slice(0, note.line).filter(l => /^fn \w|^test /.test(l)).pop();
    const called = isPromise ? name : /^fn (\w+)|^test "it's (\w+)/.exec(above).slice(1).find(Boolean);
    // Whatever it's given is wrong, so anything will do.
    if (isFail && !when) continue;
    const values = [...when.matchAll(/is (-?\d+)|has (\d+) item/g)].map(m => m[1] || `some(${m[2]})`);
    tries.push('print("EXAMPLE")', `print(attempt(fn() = ${called}(${values.join(', ')})))`);
    expected.push(isFail ? 'err("EXPECT' : isPlace ? 'err("there\'s no item at position ' : `err("${name} ${isPromise ? 'promises' : 'needs'} `);
  }
  fs.writeFileSync(file, source + tries.join('\n') + '\n');
  const ran = run(rove, ['run', file]);
  const lines = ran.stdout.split('\n').filter(Boolean);
  for (const line of lines) {
    const broke = /^BROKEN (\w+) (\w+) promises/.exec(line);
    if (broke && broke[1] === broke[2]) {
      problem(start, `proved, but ${line}`);
      break;
    }
  }
  const stuck = lines.find(line => line.startsWith('STUCK'));
  if (stuck) problem(start, `passes whatever it's given, but ${stuck}`);
  const got = lines.filter((_, at) => lines[at - 1] === 'EXAMPLE');
  if (got.length !== expected.length) problem(start, `it stopped early: ${ran.stderr}`);
  expected.forEach((want, at) => {
    if (got[at] && !got[at].startsWith(want)) problem(start, `expected ${want}...") and got ${got[at]}`);
  });
}
fs.rmSync(folder, { recursive: true });
if (count.proved === 0 || count.broken === 0) {
  console.log('Nothing was proved, or nothing broken, so this tried nothing.');
  problems++;
}
console.log(`from seed ${first}: ${JSON.stringify(count)}, ${problems} problems`);
process.exit(problems > 0 ? 1 : 0);
