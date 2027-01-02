// The Rove runtime for JavaScript: what a Rove program built for the web
// (or run with `rove run --js`) runs on.
//
// It is the C runtime (rove.c) written again in JavaScript, so a program
// prints the same things and stops with the same reports either way.
//
// Values
//   nothing is null, true/false are booleans, text is a string. Lists,
//   dictionaries, results, records and functions are the classes below.
//
// Numbers
//   A whole number is a plain JavaScript number while it fits exactly
//   (up to 9007199254740991), which is fast, and a BigInt beyond that, up
//   to 9223372036854775807 as in C. Every operation checks, so a whole
//   number never silently goes wrong: it moves to a BigInt, or stops with
//   "too big".
//
//   A decimal is a plain number that isn't whole, like 2.5. A decimal
//   that happens to be whole, like 2.0 or 1e20, is kept in an RvDec box,
//   so it stays a decimal (1e20 * 10 mustn't stop with "too big").
//   So a plain number with Number.isInteger true is always a whole
//   number, and always exact.
//
// Errors
//   Anything that goes wrong calls rv_stop(), which throws. The top of the
//   program catches it and prints the "Stopped:" report; attempt(...)
//   catches it and gives back err(message).

"use strict";

const RV_MAX = 9223372036854775807n;
const RV_MIN = -9223372036854775808n;
const RV_SAFE = 9007199254740991n;

// A decimal that happens to be whole, like 2.0 (see Numbers above).
class RvDec {
    constructor(v) {
        this.v = v;
    }
}

class RvList {
    constructor(items) {
        this.items = items;
        this.own = false; // see rv_add_to
        this.locked = false;
        this.copied = 0; // see rv_may_change
    }
}

// A dictionary keeps its keys in the order they were added. Most have a
// few keys, and those are kept side by side, [key, value, key, value, ...]:
// quicker to make and to look along than a Map. A dictionary with more
// than RV_FEW keys has a Map instead, from a key's tag (see rv_key_tag) to
// [key, value].
const RV_FEW = 8;
// Items `at` to `end` of an array that may only grow meanwhile.
class RvWalk {
    constructor(items, at, end) {
        this.items = items;
        this.at = at;
        this.end = end;
    }
    [Symbol.iterator]() {
        return this;
    }
    next() {
        return this.at < this.end ? { done: false, value: this.items[this.at++] } : { done: true, value: undefined };
    }
}

class RvDict {
    constructor(few) {
        this.few = few; // or null once `many` has them
        this.many = null;
        this.order = null; // the keys of `many` from `from` on, once a loop asked
        this.from = 0;
        this.own = false; // see rv_add_to
        this.locked = false;
        this.copied = 0; // see rv_may_change
    }
    get size() {
        return this.few !== null ? this.few.length / 2 : this.many.size;
    }
    // Where a key is in `few`, or -1.
    place(tag) {
        const few = this.few;
        for (let i = 0; i < few.length; i += 2) if (few[i] === tag) return i;
        // A number may be there as a decimal: 1.0 for 1.
        if (typeof tag !== "string") for (let i = 0; i < few.length; i += 2) if (rv_key_tag(few[i]) === tag) return i;
        return -1;
    }
    // A key's value, or undefined (which no Rove value is) without it.
    get(tag) {
        if (this.few !== null) {
            const i = this.place(tag);
            return i < 0 ? undefined : this.few[i + 1];
        }
        const pair = this.many.get(tag);
        return pair === undefined ? undefined : pair[1];
    }
    put(key, value) {
        const tag = rv_key_tag(key);
        if (this.few !== null) {
            const i = this.place(tag);
            if (i >= 0) this.few[i + 1] = value;
            else if (this.few.length < 2 * RV_FEW) this.few.push(key, value);
            else {
                this.many = new Map();
                for (const pair of this.pairs()) this.many.set(rv_key_tag(pair[0]), pair);
                this.few = null;
                this.many.set(tag, [key, value]);
            }
            return;
        }
        const pair = this.many.get(tag);
        if (pair) pair[1] = value;
        else {
            this.many.set(tag, [key, value]);
            if (this.order !== null) this.order.push(key);
        }
    }
    remove(tag) {
        if (this.few !== null) this.few.splice(this.place(tag), 2);
        else {
            this.many.delete(tag);
            if (this.order === null) return;
            // Taking out the oldest key again and again is quick.
            if (rv_key_tag(this.order[this.from]) !== tag) this.order = null;
            else if (++this.from > 1000 && this.from * 2 > this.order.length) {
                this.order = this.order.slice(this.from);
                this.from = 0;
            }
        }
    }
    keys() {
        if (this.few === null) return Array.from(this.many.values(), (pair) => pair[0]);
        const keys = [];
        for (let i = 0; i < this.few.length; i += 2) keys.push(this.few[i]);
        return keys;
    }
    // The keys as they are now, for a loop that may stop early.
    walk() {
        if (this.few !== null) return this.keys();
        if (this.order === null) {
            this.order = this.keys();
            this.from = 0;
        }
        return new RvWalk(this.order, this.from, this.order.length);
    }
    values() {
        if (this.few === null) return Array.from(this.many.values(), (pair) => pair[1]);
        const values = [];
        for (let i = 1; i < this.few.length; i += 2) values.push(this.few[i]);
        return values;
    }
    // [key, value] for each, to read (changing a pair may change nothing).
    pairs() {
        if (this.few === null) return this.many.values();
        const pairs = [];
        for (let i = 0; i < this.few.length; i += 2) pairs.push([this.few[i], this.few[i + 1]]);
        return pairs;
    }
    // Keys and values side by side, to read.
    flat() {
        return this.few !== null ? this.few : Array.from(this.many.values()).flat(1);
    }
    // Put change(value) in place of every value.
    change(change) {
        if (this.few === null) for (const pair of this.many.values()) pair[1] = change(pair[1]);
        else for (let i = 1; i < this.few.length; i += 2) this.few[i] = change(this.few[i]);
    }
}

class RvResult {
    constructor(ok, value) {
        this.ok = ok;
        this.value = value;
    }
}

// What spawn gives back: see "tasks".
class RvTask {
    constructor(from) {
        this.value = null;
        this.stop = null;
        this.from = from;
        this.looked = false;
    }
}

class RvFunc {
    constructor(code, name, param_names, nparams, nrequired, builtin) {
        this.code = code; // (argv, settings) => value
        this.name = name;
        this.param_names = param_names;
        this.nparams = nparams; // -1: any number
        this.nrequired = nrequired;
        this.builtin = builtin;
    }
}

// A `type` written in Rove: kinds are "any", "number", "text", "bool",
// "list", "dict", "function" or another RvType.
class RvType {
    // `is_dict`: it was made with `dict`, and `fields` are keys that a
    // dictionary has.
    constructor(name, described, fields, kinds, is_dict = false) {
        this.name = name;
        this.described = described;
        this.fields = fields;
        this.kinds = kinds;
        this.operators = null; // what +, -, *, / and % call: see rv_by_type
        this.is_dict = is_dict;
        this.defaults = null; // "011" when the second and third field have a default
        this.make = null; // makes one, with the defaults for what isn't given
        if (!is_dict) rv_known_type(this);
    }
}

// Every type the program has, by name, so a record that went to the page
// as {"$type": "Todo", ...} comes back as a Todo. A name two types share
// (a program's Todo and a package's) is kept as null: it can't be told apart.
const rv_types_by_name = new Map();
function rv_known_type(t) {
    rv_types_by_name.set(t.name, rv_types_by_name.has(t.name) ? null : t);
}

class RvRecord {
    constructor(type, fields) {
        this.type = type;
        this.fields = fields;
        this.locked = false;
        this.copied = 0; // see rv_may_change
    }
}

// Something from JavaScript that can't be copied into Rove, like a canvas.
class RvHandle {
    constructor(object) {
        this.object = object;
    }
}

// Thrown by rv_stop.
class RvStop {
    constructor(message, w, fix) {
        this.message = message;
        this.w = w;
        this.fix = fix;
    }
}

// Thrown when an expect fails, back to its test block.
class RvTestFail {}

// Thrown by an expect that isn't true for the values being tried.
class RvRuleBroken {
    constructor(message, w) {
        this.message = message;
        this.w = w;
    }
}

// Thrown by system.exit.
class RvExit {
    constructor(code) {
        this.code = code;
    }
}

const RV_NOWHERE = [0, 0, 0, 0];

const rv_is_whole = (v) => (typeof v === "number" ? Number.isInteger(v) : typeof v === "bigint");
const rv_is_decimal = (v) => (typeof v === "number" ? !Number.isInteger(v) : v instanceof RvDec);
const rv_is_number = (v) => typeof v === "number" || typeof v === "bigint" || v instanceof RvDec;
const rv_is_text = (v) => typeof v === "string";
// For lines of sums written with plain numbers (js_straight.rs): a number
// that's small enough to be one, a decimal, and the plain number in either.
const rv_quick = (v) => typeof v === "number" || v instanceof RvDec;
const rv_is_dec = (v) => (typeof v === "number" ? !Number.isInteger(v) : v instanceof RvDec);
const rv_raw = (v) => (typeof v === "number" ? v : v.v);
function rv_div_raw(a, b, w) {
    if (b === 0) rv_stop(w, null, "I can't divide by zero.");
    return a / b;
}
const rv_sqrt_raw = (x, w) => (x < 0 ? rv_raw(rv_math_sqrt(rv_dec(x), w)) : Math.sqrt(x));
const rv_sin_raw = (x, w) => rv_raw(rv_math_sin(x, w));
const rv_cos_raw = (x, w) => rv_raw(rv_math_cos(x, w));
const rv_tan_raw = (x, w) => rv_raw(rv_math_tan(x, w));
const rv_as_double = (v) => (typeof v === "number" ? v : typeof v === "bigint" ? Number(v) : v.v);

// A decimal from a JavaScript number: boxed if it's whole, so it stays
// a decimal.
const rv_dec = (d) => (Number.isInteger(d) ? new RvDec(d) : d);

// A whole number from a BigInt: a plain number if it fits exactly, or
// a stop if it's past what a whole number can hold.
function rv_whole(b, w) {
    if (b > RV_MAX || b < RV_MIN) rv_too_big(w);
    return b <= RV_SAFE && b >= -RV_SAFE ? Number(b) : b;
}

// A whole number as a BigInt, for exact work with big ones.
const rv_big = (v) => (typeof v === "bigint" ? v : BigInt(v));

// A whole number from a number value (a decimal like 3.0 counts), or
// undefined if it isn't one.
function rv_whole_or_undefined(v) {
    if (typeof v === "number") return Number.isInteger(v) ? v : undefined;
    if (typeof v === "bigint") return v;
    if (v instanceof RvDec && Math.abs(v.v) < 9.2e18) return rv_whole(BigInt(v.v), RV_NOWHERE);
    return undefined;
}

// ------------------------------------------------------------ output

// Where printing goes: the terminal under node, or the page's own function.
const rv_node = typeof process !== "undefined" && process.versions && process.versions.node && typeof window === "undefined";

// A file's name is bytes, and JavaScript shows those that aren't text as
// \ufffd. The bytes of such names are kept as they're listed, and used when a
// path has one in it. null: two names look the same, so neither is meant.
const rv_odd_names = new Map();

function rv_any_names(fs) {
    const as_bytes = (path) => {
        if (typeof path !== "string" || !path.includes("\ufffd")) return path;
        const parts = path.split("/").map((part) => rv_odd_names.get(part) ?? Buffer.from(part));
        return Buffer.concat(parts.flatMap((part, i) => (i === 0 ? [part] : [Buffer.from("/"), part])));
    };
    const own = {
        readdirSync(path) {
            return fs.readdirSync(as_bytes(path), { encoding: "buffer" }).map((bytes) => {
                const name = bytes.toString();
                if (name.includes("\ufffd") && !Buffer.from(name).equals(bytes)) {
                    const known = rv_odd_names.get(name);
                    rv_odd_names.set(name, known === undefined || (known && known.equals(bytes)) ? Buffer.from(bytes) : null);
                }
                return name;
            });
        },
    };
    const two_paths = ["copyFileSync", "renameSync", "symlinkSync"];
    const one_path = ["appendFileSync", "chmodSync", "existsSync", "lstatSync", "mkdirSync", "readFileSync", "readlinkSync", "realpathSync"];
    for (const name of [...one_path, "rmSync", "rmdirSync", "statSync", "unlinkSync", "writeFileSync"])
        own[name] = (path, ...rest) => fs[name](as_bytes(path), ...rest);
    for (const name of two_paths) own[name] = (from, to, ...rest) => fs[name](as_bytes(from), as_bytes(to), ...rest);
    return Object.assign(Object.create(fs), own);
}

let rv_fs = null;
if (rv_node) {
    try {
        rv_fs = rv_any_names(require("fs"));
    } catch (e) {
        rv_fs = null;
    }
}

let rv_out_chunks = [];
let rv_out_size = 0;
let rv_page_out = null; // set by the page: (text) => void
let rv_page_err = null;

function rv_flush() {
    if (!rv_out_chunks.length) return;
    const text = rv_out_chunks.join("");
    rv_out_chunks = [];
    rv_out_size = 0;
    rv_write_fd(1, text);
}

let rv_out_failed = false;
function rv_write_fd(fd, text) {
    if (rv_page_out) {
        (fd === 1 ? rv_page_out : rv_page_err || rv_page_out)(text);
    } else if (rv_fs) {
        const bytes = Buffer.from(text, "utf8");
        let done = 0;
        while (done < bytes.length) {
            try {
                done += rv_fs.writeSync(fd, bytes, done, bytes.length - done);
            } catch (e) {
                if (e.code === "EAGAIN") continue;
                // A full disk, say: the program says so at its end, and its
                // code isn't 0. Nobody reading any more is fine.
                if (!rv_out_failed && e.code !== "EPIPE") {
                    rv_out_failed = true;
                    process.on("exit", (code) => {
                        const why = rv_file_why(e);
                        rv_fs.writeSync(2, `Stopped: some of what was printed couldn't be written: ${why}.\n`);
                        if (!code) process.exitCode = 1;
                    });
                }
                return;
            }
        }
    } else if (fd === 1) {
        console.log(text.replace(/\n$/, ""));
    } else {
        console.error(text.replace(/\n$/, ""));
    }
}

function rv_err_write(text) {
    rv_flush();
    rv_write_fd(2, text);
}

// Everything the program prints goes through here.
function rv_out(text) {
    if (rv_testing) {
        if (rv_in_test) rv_test_held += text;
        return;
    }
    rv_out_chunks.push(text);
    rv_out_size += text.length;
    if (rv_out_size > 65536) rv_flush();
}

// What tests print themselves: straight out.
function rv_test_print(text) {
    rv_out_chunks.push(text);
    rv_out_size += text.length;
}

// ------------------------------------------------------------ the source files

let rv_files = [];
let rv_depth = 0;
const RV_MAX_DEPTH = 100000;
let rv_calls = []; // where, name, where, name, ... of each function running now, innermost last

// ------------------------------------------------------------ sections

class RvSection {
    constructor(name, file, line) {
        this.name = name;
        this.file = file;
        this.line = line;
        this.total = 0;
        this.started = 0;
        this.calls = 0;
        this.active = 0;
        this.seen = false;
    }
}

let rv_sections_seen = [];
let rv_section_stack = [];
const rv_clock_start = typeof performance !== "undefined" ? performance.now() : Date.now();
const rv_now = () => (typeof performance !== "undefined" ? performance.now() : Date.now()) / 1000;

function rv_section_enter(s) {
    if (!s.seen) {
        s.seen = true;
        rv_sections_seen.unshift(s);
    }
    s.calls++;
    if (s.active++ === 0) s.started = rv_now();
    rv_section_stack.push(s);
}

function rv_section_leave(s) {
    if (--s.active === 0) s.total += rv_now() - s.started;
    if (rv_section_stack.length) rv_section_stack.pop();
}

function rv_print_times() {
    rv_flush();
    let out = "\nTime in each section:\n";
    if (!rv_sections_seen.length) {
        out += "  (no sections ran; name a part of the program like <setup>: to time it)\n";
        rv_err_write(out);
        return;
    }
    for (const s of rv_sections_seen) if (s.active) s.total += rv_now() - s.started;
    const all = rv_sections_seen.slice();
    for (let a = 1; a < all.length; a++)
        for (let b = a; b > 0 && all[b].total > all[b - 1].total; b--) [all[b], all[b - 1]] = [all[b - 1], all[b]];
    for (const s of all)
        out += `  ${s.name.padEnd(24)} ${(s.total * 1000).toFixed(3).padStart(10)} ms  ${String(s.calls).padStart(8)} run${s.calls === 1 ? " " : "s"}  (line ${s.line})\n`;
    rv_err_write(out);
}

// Where each call into a library was made, innermost last.
let rv_library_calls = [];

function rv_library_call(w) {
    rv_library_calls.push(w);
}
function rv_library_return() {
    rv_library_calls.pop();
}

function rv_is_standard(w) {
    return w[1] > 0 && w[0] < rv_files.length && rv_files[w[0]].name.includes("(standard library)");
}

// A report about something inside the standard library points at the line
// of your program that called it, which is the line you can change.
function rv_your_line(w) {
    if (!rv_is_standard(w)) return w;
    for (let i = rv_library_calls.length - 1; i >= 0; i--)
        if (!rv_is_standard(rv_library_calls[i])) return rv_library_calls[i];
    return w;
}

function rv_report(label, w, message, pointer, fix) {
    let out = `${label}: ${message}\n`;
    const inside = w;
    w = rv_your_line(w);
    if (w[1] > 0 && w[0] < rv_files.length) {
        const file = rv_files[w[0]];
        if (rv_section_stack.length)
            out += `  --> ${file.name}, line ${w[1]}, in ${rv_section_stack[rv_section_stack.length - 1].name}\n`;
        else out += `  --> ${file.name}, line ${w[1]}\n`;
        if (w[1] <= file.lines.length) {
            const num = String(w[1]);
            const pad = " ".repeat(num.length);
            const code = file.lines[w[1] - 1].replace(/[ \t\r]+$/, "");
            out += ` ${pad} |\n`;
            out += ` ${num} | ${code}\n`;
            out += ` ${pad} | ${" ".repeat(Math.max(w[2] - 1, 0))}${"^".repeat(w[3] > 0 ? w[3] : 1)}`;
            if (pointer) out += ` ${pointer}`;
            out += "\n";
        }
        if (inside[0] !== w[0] || inside[1] !== w[1]) {
            out += `  (it stopped inside ${rv_files[inside[0]].name}, line ${inside[1]})\n`;
        } else if (rv_library_calls.length > 0 && !rv_is_standard(w)) {
            const top = Math.min(rv_library_calls.length, 256);
            for (let i = top - 1; i >= 0 && i >= top - 5; i--) {
                const from = rv_library_calls[i];
                if (!rv_is_standard(from) && from[0] < rv_files.length)
                    out += `  called from ${rv_files[from[0]].name}, line ${from[1]}\n`;
            }
        }
    }
    if (fix) out += "\n  Fix: " + fix.split("\n").join("\n       ") + "\n";
    rv_err_write(out);
}

// ------------------------------------------------------------ tests

let rv_testing = false;
let rv_test_only = null;
let rv_proved = []; // what `rove test` proved, by name
let rv_examples = []; // and numbers that should go wrong: "name 1 -2"
let rv_in_test = false;
let rv_tests_passed = 0;
let rv_tests_failed = 0;
let rv_test_name = null;
let rv_test_held = "";
let rv_test_saved = null;

// `pretend files.read(path):` in a test. Each function that any test stands
// in for has a number; rv_pretending says which have a stand-in now. While
// one runs it is set aside, so it can call the real function.
let rv_pretending = [];
const rv_stand_ins = [];
const rv_set_aside = [];
const rv_pretends = (slot) => rv_pretending[slot] === true;

function rv_stand_ins_back_to(count) {
    while (rv_set_aside.length > count) rv_pretending[rv_set_aside.pop()] = true;
}

// A test's stand-ins end with it.
function rv_stop_pretending() {
    rv_set_aside.length = 0;
    rv_pretending = [];
}

// From here to the end of the test, `f` stands in for function `slot`.
function rv_start_pretending(slot, name, f) {
    rv_stand_ins[slot] = { name, f };
    rv_pretending[slot] = true;
}

// Call what stands in for function `slot`. `gives` is the kind of value the
// real one always gives back, as in rove.c.
function rv_stand_in(slot, args, gives, w) {
    const { name, f } = rv_stand_ins[slot];
    const given = [];
    for (let i = 0; i < f.nparams; i++) given.push(args[i] === undefined ? null : args[i]);
    const before = rv_set_aside.length;
    rv_pretending[slot] = false;
    rv_set_aside.push(slot);
    const got = rv_call(f, given, w);
    rv_stand_ins_back_to(before);
    const [fits, real] = {
        n: [rv_is_number(got), "a number"],
        t: [typeof got === "string", "text"],
        b: [typeof got === "boolean", "true or false"],
        l: [got instanceof RvList, "a list"],
        d: [got instanceof RvDict, "a dictionary"],
        "-": [true, ""],
    }[gives];
    if (!fits)
        rv_stop(
            w,
            'give back the same kind of value. To pretend that it failed, use stop("...").',
            `${name} gives back ${real}, but the pretend one gave back ${rv_type_name(got)}.`
        );
    return got;
}

function rv_test_begin(name) {
    if (rv_test_only) {
        if (rv_test_only[0] === "<") {
            if (!rv_section_stack.some((s) => s.name === rv_test_only)) return false;
        } else if (!name.includes(rv_test_only)) {
            return false;
        }
    }
    rv_in_test = true;
    rv_expects = 0;
    rv_test_name = name;
    rv_test_held = "";
    rv_test_saved = rv_save_state();
    return true;
}

// How many expect lines the test has reached.
let rv_expects = 0;

// A test that has an expect, and ended without reaching one, tested nothing.
function rv_test_expected(w) {
    if (rv_expects === 0) rv_test_fail("this expect was never reached, and no other one was, so nothing was tested", w);
}

function rv_test_pass() {
    rv_tasks_end(rv_test_saved.tasks);
    rv_in_test = false;
    rv_stop_pretending();
    rv_tests_passed++;
    rv_test_print(`ok      ${rv_test_name}\n`);
}

function rv_test_fail(why, w) {
    if (rv_try_rule) throw new RvRuleBroken(why, w);
    rv_in_test = false;
    rv_stop_pretending();
    rv_tests_failed++;
    let out = `FAILED  ${rv_test_name}\n`;
    out += "        " + why.split("\n").join("\n        ") + "\n";
    w = rv_your_line(w);
    if (w[1] > 0 && w[0] < rv_files.length) out += `        --> ${rv_files[w[0]].name}, line ${w[1]}\n`;
    if (rv_test_held.length) {
        out += "        It printed:\n";
        const held = rv_test_held;
        for (let i = 0; i < held.length; i++) {
            if (i === 0 || held[i - 1] === "\n") out += "          ";
            out += held[i];
        }
        if (held[held.length - 1] !== "\n") out += "\n";
    }
    rv_test_print(out);
    rv_restore_state(rv_test_saved);
    throw new RvTestFail();
}

// A test block: runs body, catching a failed expect or a stop.
function rv_test(name, body) {
    if (!rv_testing || !rv_test_begin(name)) return;
    try {
        body();
        rv_test_pass();
    } catch (e) {
        if (e instanceof RvTestFail) return;
        const stop = rv_as_stop(e);
        if (!stop) throw e;
        try {
            rv_test_fail(`it stopped: ${stop.message}`, stop.w);
        } catch (f) {
            if (!(f instanceof RvTestFail)) throw f;
        }
    }
}

function rv_expect_compare_failed(code, left_text, left, right_text, right, w) {
    let why = `expected ${code}`;
    let [one, other] = [rv_brief(left), rv_brief(right)];
    // 51 and 50.99999999999999 look the same in ten digits.
    if (one === other && rv_is_number(left) && rv_is_number(right))
        [one, other] = [left, right].map((n) => (rv_is_whole(n) ? rv_brief(n) : String(rv_as_double(n)).replace(/e([+-])(\d)$/, "e$10$2")));
    if (left_text) why += `\n  ${left_text} is ${one}`;
    if (right_text) why += `\n  ${right_text} is ${other}`;
    rv_test_fail(why, w);
}

function rv_expect_check(code, value, w) {
    if (typeof value !== "boolean")
        rv_test_fail(`expect needs true or false, but ${code} is ${rv_type_name(value)}`, w);
    if (value) return;
    if (code === "false") rv_test_fail("expect false always fails", w);
    rv_test_fail(`expected ${code}, but it was false`, w);
}

// -------------------------------------------------- needs and promises

// The call being made to a function with a `needs` line, so a report can
// point at the call instead of at the function.
let rv_called_from = null;
function rv_called(args, w) {
    rv_called_from = w;
    return args;
}
function rv_take_call() {
    const from = rv_called_from;
    rv_called_from = null;
    return from;
}

// For rv_try_promises: what the last stop was about ("needs", "promise" or
// null), and how deep in calls it was.
let rv_broke = null;
let rv_broke_depth = 0;
let rv_broke_kind = false; // a value of the wrong kind was given
// A test for any values is being tried, by rv_try_promises.
let rv_try_rule = false;

function rv_promise_broken(needs, name, said, from, w) {
    rv_broke = needs ? "needs" : "promise";
    rv_broke_depth = rv_depth;
    let fix = `the mistake is in ${name}, not in the code that called it.`;
    if (needs) {
        fix = `call ${name} only when that's true.`;
        if (from) fix += ` It says so on line ${w[1]}${w[0] !== from[0] ? ` of ${rv_files[w[0]].name}` : ""}.`;
    }
    rv_stop(needs && from ? from : w, fix, said);
}

function rv_promise_compare_failed(needs, name, code, left_text, left, right_text, right, from, w) {
    const sides = [];
    if (left_text) sides.push(`${left_text} is ${rv_brief(left)}`);
    if (right_text) sides.push(`${right_text} is ${rv_brief(right)}`);
    if (sides.length === 2 && rv_is_number(left) && rv_is_number(right) && rv_brief(left) === rv_brief(right) && !rv_equal(left, right))
        sides[1] += " (they differ by a rounding too small to show)";
    const why = sides.length ? sides.join(" and ") : "that's never true";
    rv_promise_broken(needs, name, `${name} ${needs ? "needs" : "promises"} ${code}, but ${why}.`, from, w);
}

function rv_promise_check(needs, name, code, value, from, w) {
    const word = needs ? "needs" : "promises";
    if (typeof value !== "boolean")
        rv_stop(
            w,
            "compare it with something, like x > 0.",
            `${word} takes something true or false, but ${code} is ${rv_type_name(value)}.`
        );
    if (value) return;
    rv_promise_broken(needs, name, `${name} ${word} ${code}, but that isn't true.`, from, w);
}

// ------------------------------------------------- trying out promises

// The same as in rove.c, down to the numbers, so both find the same thing.
let rv_try_until = 0; // when the call being tried has taken too long
let rv_try_enters = 0;
let rv_try_slow = false;
let rv_try_seed = 1;
let rv_try_params = ""; // a rule's values, like "a, b: number"
let rv_try_strict = false; // any stop is a failure: the kinds are chosen

// Has the call being tried taken too long? Asked by every function, and by
// each `while` in a file with promises.
function rv_still_trying() {
    if (rv_try_until && (++rv_try_enters & 255) === 0 && Date.now() > rv_try_until) {
        rv_try_slow = true;
        rv_stop(RV_NOWHERE, null, "it took too long.");
    }
}

function rv_try_random(below) {
    rv_try_seed = (Math.imul(rv_try_seed, 1103515245) + 12345) & 0x7fffffff;
    return (rv_try_seed >>> 8) % below;
}

function rv_try_long(size) {
    return size >= 50 && size % 10 === 9 ? 10 + rv_try_random(91) : 0;
}

function rv_try_make(kind, size, longer) {
    const most = size < 10 ? 3 : size < 50 ? 20 : size < 150 ? 100 : 1000;
    let length = size === 0 ? 0 : rv_try_random(Math.min(Math.floor(size / 20) + 3, 9));
    if (longer) length = longer;
    if (kind === "number") return size === 0 ? 0 : rv_try_random(2 * most + 1) - most;
    if (kind === "bool") return size !== 0 && rv_try_random(2) === 1;
    const items = [];
    for (let i = 0; i < length; i++) {
        if (kind === "text") items.push(["a", "b", "c", " ", "A", "1", "\u00e9"][rv_try_random(7)]);
        else items.push(rv_try_make(kind === "numbers" ? "number" : "text", size, 0));
    }
    return kind === "text" ? items.join("") : new RvList(items);
}

// Call f with copies of these values: it may change a list. With `small`
// values a call that takes a whole second is one that never ends.
function rv_try_once(name, f, values, small) {
    const saved = rv_save_state();
    const given = values.map((v) => (v instanceof RvList ? new RvList(v.items.slice()) : v));
    const shown = values.map((v) => rv_show(v, true));
    let call = `${name}(${shown.join(", ")})`;
    if (rv_try_rule) {
        const each = rv_try_params.split(", ").map((param, i) => `${param.split(":")[0]} is ${shown[i]}`);
        call = each.length > 1 ? `${each.slice(0, -1).join(", ")} and ${each[each.length - 1]}` : each[0];
    }
    rv_broke = null;
    rv_broke_kind = false;
    rv_try_slow = false;
    rv_try_until = Date.now() + (small ? 1000 : 300);
    try {
        rv_call(f, given, RV_NOWHERE);
        return { outcome: "fine", call };
    } catch (e) {
        if (e instanceof RvRuleBroken) return { outcome: "broken", call, stop: e };
        const stop = rv_as_stop(e);
        if (!stop) throw e;
        let outcome = "wrong kind";
        if (rv_try_slow) outcome = small ? "endless" : "not allowed";
        else if (rv_broke === "needs" && rv_broke_depth === saved.depth + 1) outcome = "not allowed";
        else if (rv_try_rule) outcome = rv_try_strict ? "crashed" : "wrong kind";
        else if (rv_broke) outcome = "broken";
        else if (/divide by zero|no item at position|kept calling itself/.test(stop.message)) outcome = "crashed";
        return { outcome, call, stop };
    } finally {
        rv_try_until = 0;
        rv_restore_state(saved);
    }
}

function rv_try_fails(outcome) {
    return outcome === "broken" || outcome === "crashed" || outcome === "endless";
}

// The ways to make a value simpler, simplest first.
function rv_try_simpler(v) {
    if (v === 0) return [];
    if (typeof v === "number") return [0, Math.trunc(v / 2) + 0, v > 0 ? v - 1 : v + 1, Math.abs(v)];
    if (typeof v === "boolean") return [false];
    if (typeof v === "string") {
        const letters = Array.from(v);
        const shorter = letters.map((_, i) => letters.filter((_, j) => j !== i).join(""));
        // As in rove.c: how long is counted in bytes, and so is half of it.
        const bytes = letters.reduce((sum, c) => sum + (c === "\u00e9" ? 2 : 1), 0);
        if (bytes <= 16) return shorter;
        let half = 0;
        for (let at = 0; at < Math.floor(bytes / 2); half++) at += letters[half] === "\u00e9" ? 2 : 1;
        return [letters.slice(0, half).join(""), letters.slice(half).join(""), ...shorter];
    }
    const out = v.items.map((_, i) => new RvList(v.items.filter((_, j) => j !== i)));
    if (v.items.length > 8) out.push(new RvList(v.items.map((x) => (typeof x === "string" ? "" : 0))));
    // A long list: first keep only the first half, or the last.
    const half = Math.floor(v.items.length / 2);
    if (v.items.length > 16) out.unshift(new RvList(v.items.slice(0, half)), new RvList(v.items.slice(half)));
    for (let i = 0; i < v.items.length; i++)
        for (const item of rv_try_simpler(v.items[i])) out.push(new RvList(v.items.map((x, j) => (j === i ? item : x))));
    return out;
}

// As in rove.c: lists that are as long as each other get shorter together.
// Gives back how many calls it made, and whether one of them still fails.
function rv_try_shorter_together(name, f, values, small) {
    const lists = values.filter((v) => v instanceof RvList);
    const alike = lists.filter((v) => v.items.length === lists[0].items.length);
    if (alike.length < 2) return [0, false];
    const len = alike[0].items.length;
    const ways = alike.map(rv_try_simpler);
    const before = values.slice();
    let runs = 0;
    for (let way = 0; way < len + (len > 16 ? 2 : 0); way++) {
        before.forEach((v, i) => (values[i] = alike.includes(v) ? ways[alike.indexOf(v)][way] : v));
        runs++;
        if (rv_try_fails(rv_try_once(name, f, values, small).outcome)) return [runs, true];
    }
    before.forEach((v, i) => (values[i] = v));
    return [runs, false];
}

// A test for any values that couldn't be tried has shown nothing.
function rv_try_gave_up(title, w, why) {
    rv_tests_failed++;
    let out = `FAILED  ${title}\n        ${why}.\n`;
    if (w[1] > 0 && rv_files[w[0]]) out += `        --> ${rv_files[w[0]].name}, line ${w[1]}\n`;
    rv_test_print(out);
}

// What a list holds is only looked at when it's used, so go by what's said.
function rv_try_said(param, kind) {
    const said = param.split(": ")[1] || "";
    if (said.startsWith("list of text")) return kind === "texts";
    if (said.startsWith("list of number")) return kind === "numbers";
    return !said.startsWith("list of");
}

// Does the function say that it takes this kind of value here?
function rv_try_meant(param, kind) {
    const said = param.split(": ")[1] || "";
    if (kind === "texts" || kind === "numbers") return said === (kind === "texts" ? "list of text" : "list of number");
    return said === kind;
}

function rv_try_promises(name, f, n, params, promises, why_not, w) {
    const rule = name[0] === '"';
    if (rv_test_only && (rv_test_only[0] === "<" || !name.includes(rv_test_only))) return;
    const title = rule ? name.slice(1, -1) : `${name} ${promises ? "keeps its promises" : "works with what it needs"}`;
    if (n > 4) why_not = "it takes more than 4 values";
    if (rule && why_not) {
        rv_try_gave_up(title, w, `a test for any values can only call what works things out, but ${why_not}`);
        return;
    }
    if (why_not) {
        rv_test_print(`skipped ${title}: ${why_not}, so it isn't called with made-up values\n`);
        return;
    }
    rv_try_seed = 1;
    rv_try_params = params;
    rv_try_strict = false;
    rv_try_rule = rule;
    const all = ["number", "numbers", "text", "texts", "bool"];
    let started = Date.now();
    let kinds = null;
    let best = null;
    let best_good = -1;
    let always = ""; // one call, when it stops for every value of its kinds
    let fits = false;
    let most = 200; // the biggest values that don't take too long
    // Nothing says what kind of value each parameter takes, so find the
    // first kinds that mostly work.
    for (let way = 0; way < all.length ** n && !kinds && Date.now() - started < 5000; way++) {
        const these = [];
        for (let i = n - 1, rest = way; i >= 0; i--, rest = Math.floor(rest / all.length)) these[i] = all[rest % all.length];
        if (rule && !these.every((kind, i) => rv_try_said(params.split(", ")[i], kind))) continue;
        let good = 0;
        let bad = 0;
        let stop_seen = "";
        for (let t = 0; t < 20; t++) {
            const size = Math.min(t * 10, most);
            const values = these.map((kind) => rv_try_make(kind, size, 0));
            const { outcome, call, stop } = rv_try_once(name, f, values, size < 10);
            if (rv_try_slow) most = Math.floor(size / 2);
            if (outcome === "fine" || rv_try_fails(outcome)) good++;
            if (outcome === "wrong kind") bad++;
            if (outcome === "not allowed" && !(rule && rv_broke_kind)) fits = true;
            if (outcome === "wrong kind" && !stop_seen) stop_seen = `${call} stopped: ${stop.message}`;
            if (outcome === "endless") break;
        }
        if (good === 0 && bad > 0 && !always && these.every((kind, i) => rv_try_meant(params.split(", ")[i], kind))) always = stop_seen;
        if (good > 0 && (rule ? bad === 0 : good >= bad)) kinds = these;
        if (rule && good + bad === 0 && fits) break;
        if (good + bad > 0 && good > best_good) {
            best = these;
            best_good = good;
        }
    }
    // Nothing works every time, so the test is wrong for some values.
    if (rule && !kinds && !(fits && best_good === 0)) kinds = best;
    rv_try_strict = rule;
    if (rule && !kinds) {
        rv_try_rule = false;
        rv_try_gave_up(
            title,
            w,
            fits
                ? "none of the values I made up fit what it needs"
                : "I can only make up numbers, text, true or false, and lists of numbers or text"
        );
        return;
    }
    if (!kinds) {
        const why = fits ? "fit what it needs" : "it can work with";
        rv_test_print(
            always
                ? `skipped ${title}: it stopped for every value I made up. ${always}\n`
                : `skipped ${title}: I couldn't make up values that ${why}\n`
        );
        return;
    }
    let fine = 0;
    let long_ones = true; // until one of them takes too long
    started = Date.now();
    for (let t = 0; t < 1000 && fine < 200 && Date.now() - started < 3000; t++) {
        const size = Math.min(t % 200, most);
        const longer = long_ones ? rv_try_long(size) : 0;
        const values = kinds.map((kind) => rv_try_make(kind, size, longer));
        if (t === 0 && kinds.every((kind) => kind === "number")) {
            const example = rv_examples.find((line) => line.startsWith(`${name} `));
            if (example) example.slice(name.length + 1).split(" ").forEach((value, i) => (values[i] = Number(value)));
        }
        let tried = rv_try_once(name, f, values, size < 10);
        if (rv_try_slow && longer) long_ones = false;
        else if (rv_try_slow) most = Math.floor(size / 2);
        if (tried.outcome === "fine") fine++;
        if (n === 0 && tried.outcome === "fine") break;
        if (!rv_try_fails(tried.outcome)) continue;
        // Found one. Make the values simpler for as long as it still fails.
        let simpler = true;
        const small = tried.outcome === "endless";
        started = Date.now();
        for (let runs = 0; simpler && runs < 2000 && Date.now() - started < 5000; ) {
            const [calls, worked] = rv_try_shorter_together(name, f, values, small);
            runs += calls;
            simpler = worked;
            for (let i = 0; i < n && !simpler; i++) {
                const before = values[i];
                for (const next of rv_try_simpler(before)) {
                    if (rv_equal(before, next)) continue;
                    values[i] = next;
                    runs++;
                    if (rv_try_fails(rv_try_once(name, f, values, small).outcome)) {
                        simpler = true;
                        break;
                    }
                    values[i] = before;
                }
            }
        }
        tried = rv_try_once(name, f, values, small);
        rv_tests_failed++;
        const { call, stop } = tried;
        let out = `FAILED  ${title}\n`;
        rv_try_rule = false;
        if (rule) {
            out += `        when ${call}`;
            if (tried.outcome === "endless") out += ", it was still running after a second";
            else if (tried.outcome === "crashed") out += `, it stopped: ${stop.message}`;
            else out += `:\n        ${stop.message.split("\n").join("\n        ")}`;
            out += "\n";
            if (tried.outcome !== "broken") out += "        If those values should never get there, say so with a needs line.\n";
        } else if (tried.outcome === "crashed")
            out += `        ${call} stopped: ${stop.message}\n        If it should never be called like that, say so with a needs line.\n`;
        else if (tried.outcome === "endless")
            out += `        ${call} was still running after a second.\n        If it should never be called like that, say so with a needs line.\n`;
        else out += `        called as ${call}\n        ${stop.message}\n`;
        let at = rv_your_line(stop.w);
        if (!at || !at[1] || tried.outcome === "endless") at = w;
        if (at[1] > 0 && rv_files[at[0]]) out += `        --> ${rv_files[at[0]].name}, line ${at[1]}\n`;
        rv_test_print(out);
        return;
    }
    rv_try_rule = false;
    if (rule && fine === 0) {
        rv_try_gave_up(title, w, "none of the values I made up fit what it needs");
        return;
    }
    rv_tests_passed++;
    const calls = rule ? "time" : "call";
    const how = rv_proved.includes(name) ? "proved for whole numbers" : `tried ${fine} ${fine === 1 ? calls : `${calls}s`}`;
    rv_test_print(`ok      ${title} (${how})\n`);
}

// ------------------------------------------------------------ stopping

function rv_save_state() {
    return {
        depth: rv_depth,
        calls: rv_calls.length,
        sections: rv_section_stack.length,
        library: rv_library_calls.length,
        set_aside: rv_set_aside.length,
        tasks: rv_tasks.length,
    };
}

function rv_restore_state(s) {
    rv_depth = s.depth;
    rv_calls.length = s.calls;
    rv_section_stack.length = s.sections;
    rv_library_calls.length = s.library;
    rv_tasks.length = s.tasks;
    rv_stand_ins_back_to(s.set_aside);
}

// Stop the program with a report. `fix` may be null.
function rv_stop(w, fix, message) {
    throw new RvStop(message, w, fix);
}

// A stop, or JavaScript running out of room for calls (a function that
// calls itself forever), as a stop. Anything else is a mistake in Rove
// itself and is left alone.
function rv_as_stop(e) {
    if (e instanceof RvStop) return e;
    if (e instanceof RangeError && /call stack/i.test(e.message)) return rv_too_deep_stop();
    return null;
}

// JavaScript's own way of saying a text, list or buffer got too big to
// make, which C sees as malloc failing.
function rv_out_of_memory_error(e) {
    return e instanceof RangeError && /Invalid (string|array|typed array) length|allocation failed|out of memory/i.test(e.message);
}

function rv_too_deep_stop() {
    // The last one may be a small function that the endless one calls.
    const at = 2 * RV_DEPTH_TO_SPARE;
    const [w, name] = rv_calls.length ? rv_calls.slice(rv_calls.length > at ? -at - 2 : -2) : [RV_NOWHERE, "fn"];
    rv_depth = 0;
    const message =
        name === "fn" ? "a function kept calling itself and never stopped." : `${name} kept calling itself and never stopped.`;
    const fix =
        name[0] === "<"
            ? "make sure the section doesn't run itself, directly or through code it runs."
            : "make sure it has a way to stop, like:\n    if n == 0:\n        return 0";
    return new RvStop(message, w, fix);
}

function rv_type_name(v) {
    if (v === null || v === undefined) return v === null ? "nothing" : "a value";
    switch (typeof v) {
        case "boolean":
            return "a true/false value";
        case "bigint":
        case "number":
            return "a number";
        case "string":
            return "text";
    }
    if (v instanceof RvDec) return "a number";
    if (v instanceof RvList) return "a list";
    if (v instanceof RvDict) return "a dictionary";
    if (v instanceof RvResult) return v.ok ? "an ok(...) result" : "an err(...) result";
    if (v instanceof RvFunc) return "a function";
    if (v instanceof RvTask) return "a task";
    if (v instanceof RvRecord) return v.type.described;
    if (v instanceof RvHandle) return "a JavaScript object";
    return "a value";
}

// Reading a name before the line that makes it has run.
function rv_read(v, name, w) {
    if (v === undefined)
        rv_stop(
            w,
            `make sure the line that makes "${name}" runs before this one.`,
            `"${name}" hasn't been given a value yet when this line runs.`
        );
    return v;
}

// Calls that each keep a lot can fill the memory long before there are
// RV_MAX_DEPTH of them, and then there's nobody left to say why. So from
// 10,000 calls deep, how full it is gets looked at now and then.
let rv_depth_checked = 10000;
const RV_DEPTH_TO_SPARE = 16;

function rv_check_depth() {
    if (rv_depth > RV_MAX_DEPTH + RV_DEPTH_TO_SPARE) throw rv_too_deep_stop();
    if (rv_node) {
        const memory = require("v8").getHeapStatistics();
        if (memory.used_heap_size > memory.heap_size_limit * 0.75) throw rv_too_deep_stop();
    }
    rv_depth_checked = Math.min(rv_depth + 500, RV_MAX_DEPTH + RV_DEPTH_TO_SPARE);
}

// Every function starts with this. `w` is where its name is written.
function rv_enter(w, name) {
    rv_calls.push(w, name);
    if (++rv_depth > rv_depth_checked) rv_check_depth();
    if (rv_try_until) rv_still_trying();
}
function rv_leave() {
    rv_depth--;
    rv_calls.pop();
    rv_calls.pop();
}

// ------------------------------------------------------------ text

// Rove counts characters, not UTF-16 code units: "héllo😀" has 6.
const rv_wide = /[\uD800-\uDFFF]/;

function rv_chars(s) {
    return rv_wide.test(s) ? Array.from(s) : s.split("");
}

function rv_char_count(s) {
    if (!rv_wide.test(s)) return s.length;
    let n = 0;
    for (const _ of s) n++;
    return n;
}

// Text as UTF-8, for counting bytes.
const rv_utf8 = typeof TextEncoder !== "undefined" ? new TextEncoder() : null;
function rv_byte_length(s) {
    if (!/[^\x00-\x7f]/.test(s)) return s.length;
    return rv_utf8.encode(s).length;
}

// Text in the order of its characters' numbers, as C compares UTF-8 bytes.
function rv_text_order(a, b) {
    if (!rv_wide.test(a) && !rv_wide.test(b)) return a < b ? -1 : a > b ? 1 : 0;
    const x = Array.from(a, (c) => c.codePointAt(0));
    const y = Array.from(b, (c) => c.codePointAt(0));
    const n = Math.min(x.length, y.length);
    for (let i = 0; i < n; i++) if (x[i] !== y[i]) return x[i] < y[i] ? -1 : 1;
    return x.length > y.length ? 1 : x.length < y.length ? -1 : 0;
}

// ------------------------------------------------------------ numbers

// C's %.*g: `precision` significant digits, the shorter of the two forms.
// C's printf rounds the exact value of a number, and a tie goes to the
// even digit; JavaScript's toFixed sends a tie up. These do it C's way,
// with exact arithmetic, so 1501199875790223.25 shows as ...223.2 in
// both.

// The exact value of x (0 or more) as num / den, den a power of 2.
function rv_fraction(x) {
    const view = new DataView(new ArrayBuffer(8));
    view.setFloat64(0, x);
    const bits = view.getBigUint64(0);
    let exp = Number((bits >> 52n) & 0x7ffn);
    let mant = bits & ((1n << 52n) - 1n);
    if (exp === 0) exp = 1;
    else mant |= 1n << 52n;
    exp -= 1075;
    return exp >= 0 ? [mant << BigInt(exp), 1n] : [mant, 1n << BigInt(-exp)];
}

// num / den rounded to a whole number, a tie to the even one.
function rv_round_even(num, den) {
    let q = num / den;
    const twice = 2n * (num % den);
    if (twice > den || (twice === den && (q & 1n) === 1n)) q += 1n;
    return q;
}

// How many binary digits d has after the point. Its exact value has as
// many decimal digits after the point, the last one a 5: so toFixed can
// only meet a tie when that is one more than the digits asked for.
function rv_binary_places(d) {
    let f = Math.abs(d) % 1,
        k = 0;
    while (f !== 0) {
        f = (f * 2) % 1;
        k++;
    }
    return k;
}

// Like C's "%.*f": d with `decimals` digits after the point.
function rv_printf_f(d, decimals) {
    if (Math.abs(d) < 1e21 && decimals <= 100 && rv_binary_places(d) !== decimals + 1) return d.toFixed(decimals);
    const negative = d < 0 || Object.is(d, -0);
    const [num, den] = rv_fraction(Math.abs(d));
    const q = rv_round_even(num * 10n ** BigInt(decimals), den);
    const text = q.toString().padStart(decimals + 1, "0");
    const out = decimals ? text.slice(0, text.length - decimals) + "." + text.slice(text.length - decimals) : text;
    return (negative ? "-" : "") + out;
}

// x (more than 0) rounded to `precision` significant digits: the digits
// as a whole number q, and e so the value is about q x 10^(e - precision + 1).
function rv_significant(x, precision) {
    const [num, den] = rv_fraction(x);
    let e = Number(x.toExponential().split("e")[1]);
    for (;;) {
        const shift = precision - 1 - e;
        const q = shift >= 0 ? rv_round_even(num * 10n ** BigInt(shift), den) : rv_round_even(num, den * 10n ** BigInt(-shift));
        if (q >= 10n ** BigInt(precision)) e++;
        else if (q < 10n ** BigInt(precision - 1)) e--;
        else return { q, e };
    }
}

// Like C's "%.*g".
function rv_format_g(d, precision) {
    if (d === 0) return Object.is(d, -0) ? "-0" : "0";
    const { q, e: x } = rv_significant(Math.abs(d), precision);
    const sign = d < 0 ? "-" : "";
    if (x < -4 || x >= precision) {
        const digits = q.toString();
        let mantissa = digits.length > 1 ? digits[0] + "." + digits.slice(1) : digits;
        if (mantissa.includes(".")) mantissa = mantissa.replace(/0+$/, "").replace(/\.$/, "");
        const exp_sign = x < 0 ? "-" : "+";
        return `${sign}${mantissa}e${exp_sign}${String(Math.abs(x)).padStart(2, "0")}`;
    }
    let fixed = rv_printf_f(d, Math.max(precision - 1 - x, 0));
    if (fixed.includes(".")) fixed = fixed.replace(/0+$/, "").replace(/\.$/, "");
    return fixed;
}

// The shortest digits that read back as exactly d (d >= 0), and exp10 so
// the value is 0.DIGITS x 10^exp10.
function rv_decimal_digits(d) {
    const [mantissa, e] = d.toExponential().split("e");
    let digits = mantissa.replace(".", "");
    digits = digits.replace(/0+$/, "") || "0";
    return { digits, exp10: Number(e) + 1 };
}

// How many digits the shortest form of d has.
function rv_shortest_precision(d) {
    return rv_decimal_digits(Math.abs(d)).digits.length;
}

function rv_whole_text(i) {
    return i.toString();
}

// `x` written with exactly `places` digits after the point, rounding half
// up the way people do (2.675 -> 2.68), on the shortest digits for x.
function rv_fixed(x, places) {
    if (places > 300) places = 300;
    let digits, exp10, negative;
    if (x instanceof RvDec) x = x.v;
    else if (typeof x === "number" && Number.isInteger(x)) x = BigInt(x);
    if (typeof x === "bigint") {
        negative = x < 0n;
        digits = (negative ? -x : x).toString();
        exp10 = digits.length;
    } else {
        if (Number.isNaN(x)) return "nan";
        if (!Number.isFinite(x)) return x < 0 ? "-infinity" : "infinity";
        negative = x < 0;
        ({ digits, exp10 } = rv_decimal_digits(Math.abs(x)));
        if (digits === "0") exp10 = 1;
    }
    places = Number(places);
    const n = digits.length;
    const int_len = exp10 > 0 ? exp10 : 1;
    const total = int_len + places;
    const offset = exp10 - int_len;
    const kept = new Array(total + 1);
    kept[0] = 0;
    for (let i = 0; i < total; i++) {
        const src = i + offset;
        kept[i + 1] = src >= 0 && src < n ? digits.charCodeAt(src) - 48 : 0;
    }
    const next = total + offset;
    if (next >= 0 && next < n && digits.charCodeAt(next) - 48 >= 5) {
        for (let i = total; i >= 0; i--) {
            if (kept[i] === 9) kept[i] = 0;
            else {
                kept[i]++;
                break;
            }
        }
    }
    const whole_len = int_len + 1;
    let skip = 0;
    while (skip < whole_len - 1 && kept[skip] === 0) skip++;
    const all_zero = kept.every((k) => k === 0);
    let out = negative && !all_zero ? "-" : "";
    out += kept.slice(skip, whole_len).join("");
    if (places > 0) out += "." + kept.slice(whole_len).join("");
    return out;
}

// The quick way to show nearly every decimal from 0.0001 up to 1e15, with the
// same digits as the slow way in rv_show_number, or null when it can't be sure
// of them. rv_show_quick in rove.c says why these are the shortest digits.
function rv_show_quick(d) {
    const size = Math.abs(d);
    if (!(size >= 0.0001 && size < 1e15)) return null;
    // From 2^19 up, 10 digits after the point say exactly d.
    if (size >= 524288) return String(d);
    // Exactly halfway between two numbers: toFixed goes up, and C to the even one.
    if (Number.isInteger(size * 2048) && !Number.isInteger(size * 1024)) return null;
    const digits = size.toFixed(10);
    let end = digits.length;
    while (digits[end - 1] === "0") end--;
    if (digits[end - 1] === ".") end--;
    return (d < 0 ? "-" : "") + digits.slice(0, end);
}

function rv_show_number(v) {
    if (typeof v === "bigint") return v.toString();
    if (typeof v === "number" && Number.isInteger(v)) return String(v);
    const d = rv_as_double(v);
    if (Number.isNaN(d)) return "nan";
    if (!Number.isFinite(d)) return d < 0 ? "-infinity" : "infinity";
    if (d === Math.floor(d) && Math.abs(d) < 1e15) return BigInt(d).toString();
    if (Math.abs(d) >= 1e15) return rv_format_g(d, rv_shortest_precision(d));
    const quick = rv_show_quick(d);
    if (quick) return quick;
    // Round to 10 digits after the point, which hides tiny errors like
    // 0.30000000000000004, then use the shortest digits for that number.
    // Below 0.0001 it's the first 10 digits that aren't 0 instead, so a small
    // number is never shown as 0.
    const rounded = Number(Math.abs(d) < 0.0001 ? rv_format_g(d, 10) : rv_printf_f(d, 10));
    const precision = rv_shortest_precision(rounded);
    const exponent = Math.floor(Math.log10(Math.abs(rounded)));
    if (exponent >= -4 && exponent < 15) {
        const decimals = precision - 1 - exponent;
        return rv_printf_f(rounded, decimals > 0 ? decimals : 0);
    }
    return rv_format_g(rounded, precision);
}

// ------------------------------------------------------------ lists

function rv_list_of(items) {
    return new RvList(items);
}

// ------------------------------------------------------------ dictionaries

const RV_LOCKED_FIX = "if it needs to change, make it with var instead of let.";

function rv_check_key(key, w) {
    const t = typeof key;
    if (t === "string" || t === "bigint" || t === "number" || t === "boolean" || key === null || key instanceof RvDec) return;
    rv_stop(w, "use text or a number as the key.", `a dictionary's key can't be ${rv_type_name(key)}.`);
}

// What a dictionary's Map finds a key by: the key itself, but one number
// for equal numbers, so 1 and 1.0 are one key, as 1 == 1.0.
function rv_key_tag(key) {
    if (typeof key === "string" || !(key instanceof RvDec)) return key;
    if (Number.isSafeInteger(key.v)) return key.v;
    if (Number.isInteger(key.v) && key.v >= -(2 ** 63) && key.v < 2 ** 63) return BigInt(key.v);
    return key.v;
}

function rv_dict_put(d, key, value) {
    d.put(key, value);
}

// A key's value, or undefined if it isn't there.
function rv_dict_find(d, key) {
    return d.get(rv_key_tag(key));
}

// `{"a": 1, "b": 2}`: keys and values side by side.
function rv_dict_of(pairs, w) {
    for (let i = 0; i < pairs.length; i += 2) if (typeof pairs[i] !== "string") rv_check_key(pairs[i], w);
    if (pairs.length <= 2 * RV_FEW && !rv_same_key_twice(pairs)) return new RvDict(pairs);
    const d = new RvDict([]);
    for (let i = 0; i < pairs.length; i += 2) d.put(pairs[i], pairs[i + 1]);
    return d;
}

function rv_same_key_twice(pairs) {
    for (let i = 2; i < pairs.length; i += 2) {
        const key = pairs[i];
        if (typeof key !== "string") return true; // a number may equal another: let put look
        for (let k = 0; k < i; k += 2) if (pairs[k] === key) return true;
    }
    return false;
}

function rv_changeable_dict(target, w) {
    if (!rv_may_change(target)) rv_stop(w, RV_LOCKED_FIX, "this dictionary was made with let, so it can't change.");
    return target;
}

function rv_no_key(d, key, w) {
    if (d.size === 0)
        rv_stop(
            w,
            "use .get(key, default) when a key might be missing.",
            `there's no key ${rv_brief(key)}, because the dictionary is empty.`
        );
    let fix = "use .get(key, default) when a key might be missing. The keys are: ";
    let i = 0;
    for (const k of d.keys()) {
        if (i === 8) break;
        if (i) fix += ", ";
        fix += rv_brief(k);
        i++;
    }
    if (d.size > 8) fix += ", ...";
    rv_stop(w, fix, `there's no key ${rv_brief(key)} in this dictionary.`);
}

function rv_dict_get(dict, key, w) {
    rv_check_key(key, w);
    const value = rv_dict_find(dict, key);
    if (value === undefined) rv_no_key(dict, key, w);
    return value;
}

function rv_dict_remove(dict, key, w) {
    const d = rv_changeable_dict(dict, w);
    rv_check_key(key, w);
    const tag = rv_key_tag(key);
    if (d.get(tag) === undefined) rv_no_key(d, key, w);
    d.remove(tag);
    return null;
}

// ------------------------------------------------------------ showing

function rv_show_quoted(s) {
    let out = '"';
    for (const ch of s) {
        const c = ch.codePointAt(0);
        if (ch === '"') out += '\\"';
        else if (ch === "\\") out += "\\\\";
        else if (ch === "\n") out += "\\n";
        else if (ch === "\t") out += "\\t";
        else if (ch === "\r") out += "\\r";
        else if (c < 32 || c === 127) out += `\\u{${c.toString(16)}}`;
        else out += ch;
    }
    return out + '"';
}

const rv_showing = new Set();

function rv_show_into(parts, v, inside) {
    if (v === null || v === undefined) {
        parts.push("nothing");
        return;
    }
    switch (typeof v) {
        case "boolean":
            parts.push(v ? "true" : "false");
            return;
        case "bigint":
        case "number":
            parts.push(rv_show_number(v));
            return;
        case "string":
            parts.push(inside ? rv_show_quoted(v) : v);
            return;
    }
    if (v instanceof RvDec) {
        parts.push(rv_show_number(v));
        return;
    }
    if (v instanceof RvList) {
        if (rv_showing.has(v)) {
            parts.push("[...]");
            return;
        }
        rv_showing.add(v);
        parts.push("[");
        const items = v.items;
        for (let i = 0; i < items.length; i++) {
            if (i) parts.push(", ");
            rv_show_into(parts, items[i], true);
        }
        parts.push("]");
        rv_showing.delete(v);
    } else if (v instanceof RvDict) {
        if (rv_showing.has(v)) {
            parts.push("{...}");
            return;
        }
        rv_showing.add(v);
        parts.push("{");
        let first = true;
        for (const [k, value] of v.pairs()) {
            if (!first) parts.push(", ");
            first = false;
            rv_show_into(parts, k, true);
            parts.push(": ");
            rv_show_into(parts, value, true);
        }
        parts.push("}");
        rv_showing.delete(v);
    } else if (v instanceof RvResult) {
        parts.push(v.ok ? "ok(" : "err(");
        rv_show_into(parts, v.value, true);
        parts.push(")");
    } else if (v instanceof RvRecord) {
        const t = v.type;
        if (rv_showing.has(v)) {
            parts.push(t.name + "(...)");
            return;
        }
        rv_showing.add(v);
        parts.push(t.name + "(");
        for (let i = 0; i < t.fields.length; i++) {
            if (i) parts.push(", ");
            parts.push(t.fields[i] + ": ");
            rv_show_into(parts, v.fields[i], true);
        }
        parts.push(")");
        rv_showing.delete(v);
    } else if (v instanceof RvFunc) {
        parts.push((v.builtin ? "<built-in " : "<fn ") + v.name + ">");
    } else if (v instanceof RvTask) {
        parts.push("<task>");
    } else if (v instanceof RvHandle) {
        parts.push("<JavaScript object>");
    } else {
        parts.push("nothing");
    }
}

function rv_show(v, inside) {
    if (typeof v === "string" && !inside) return v;
    if (typeof v === "bigint") return v.toString();
    if (typeof v === "number" && Number.isInteger(v)) return String(v);
    const parts = [];
    rv_show_into(parts, v, inside);
    return parts.join("");
}

// A short text for messages: the value as shown inside a list, cut short
// if it's long (at 57 bytes, as in C).
function rv_brief(v) {
    const t = rv_show(v, true);
    if (rv_byte_length(t) <= 60) return t;
    let out = "";
    let bytes = 0;
    for (const ch of t) {
        const n = rv_byte_length(ch);
        if (bytes + n > 57) break;
        out += ch;
        bytes += n;
    }
    return out + "...";
}

// Text for the system, which takes a \u{0} for the end: "a.txt\u{0}.png" would
// be a.txt in C. Stop instead. `what` is like "a path".
function rv_uncut_text(v, what, w) {
    if (v.includes("\0"))
        rv_stop(w, 'take it out first, like t.replace("\\u{0}", ""), or refuse the text.',
            `${what} can't have the character \\u{0} in it, but this one is ${rv_brief(v)}.`);
    return v;
}

// ------------------------------------------------------------ arithmetic

function rv_truthy(v) {
    if (v === null || v === undefined) return false;
    switch (typeof v) {
        case "boolean":
            return v;
        case "bigint":
            return v !== 0n;
        case "number":
            return v !== 0;
        case "string":
            return v.length !== 0;
    }
    if (v instanceof RvDec) return v.v !== 0;
    if (v instanceof RvList) return v.items.length !== 0;
    if (v instanceof RvDict) return v.size !== 0;
    if (v instanceof RvResult) return v.ok;
    return true;
}

function rv_too_big(w) {
    rv_stop(
        w,
        "if you need bigger numbers, use a decimal, like 1.0 * x.",
        "this number got too big for a whole number (the most is 9223372036854775807)."
    );
}

function rv_check_whole(r, w) {
    return rv_whole(r, w);
}

// `a + b` where a or b is made from a type that says what + does to it,
// with a line like `+ = plus`: the function to call, or nothing.
function rv_by_type(op, a, b) {
    for (const v of [a, b]) if (v instanceof RvRecord && v.type.operators && v.type.operators[op]) return v.type.operators[op];
    return null;
}

function rv_cant_do(op, a, b, w) {
    const words = op === "-" ? "subtract" : op === "*" ? "multiply" : op === "/" ? "divide" : "find the remainder of";
    rv_stop(w, null, `I can only ${words} numbers, but got ${rv_type_name(a)} and ${rv_type_name(b)}.`);
}

// Each operation first tries two plain numbers, the common case, and
// only then the rest. `r + 0` turns -0 into 0: a whole number has no -0.

// `name += [item]` or `name += {key: value}`. A new list each time would make
// a loop slower and slower, so one made here is the variable's own, and the
// next += adds to it in place. Any other read of the variable goes through
// rv_shared, and the += after that makes a new one. rove.c does the same.
function rv_add_to(a, b, w) {
    if (a instanceof RvList && b instanceof RvList) {
        if (a.own && a !== b) {
            for (const item of b.items) a.items.push(item);
            return a;
        }
        const both = rv_add(a, b, w);
        both.own = true;
        return both;
    }
    if (a instanceof RvDict && b instanceof RvDict) {
        if (a.own && a !== b) {
            for (const [key, value] of b.pairs()) a.put(key, value);
            return a;
        }
        const both = rv_add(a, b, w);
        both.own = true;
        return both;
    }
    return rv_add(a, b, w);
}

function rv_shared(v) {
    if (v instanceof RvList || v instanceof RvDict) v.own = false;
    return v;
}

function rv_add(a, b, w) {
    if (typeof a === "number" && typeof b === "number") {
        const r = a + b;
        if (Number.isInteger(a) && Number.isInteger(b)) return Number.isSafeInteger(r) ? r : rv_whole(BigInt(a) + BigInt(b), w);
        return rv_dec(r);
    }
    if (rv_quick(a) && rv_quick(b)) return rv_dec(rv_raw(a) + rv_raw(b));
    if (rv_is_whole(a) && rv_is_whole(b)) return rv_whole(rv_big(a) + rv_big(b), w);
    if (rv_is_number(a) && rv_is_number(b)) return rv_dec(rv_as_double(a) + rv_as_double(b));
    const ta = typeof a,
        tb = typeof b;
    if (ta === "string" && tb === "string") return a + b;
    if (a instanceof RvList && b instanceof RvList) return new RvList(a.items.concat(b.items));
    if (a instanceof RvDict && b instanceof RvDict) {
        // Both together; where a key is in both, the second one's value.
        const both = new RvDict([]);
        for (const from of [a, b]) for (const [key, value] of from.pairs()) both.put(key, value);
        return both;
    }
    const own = rv_by_type("+", a, b);
    if (own) return rv_in_library(w, own, [a, b], null);
    if (ta === "string" || tb === "string")
        rv_stop(
            w,
            'put the value inside the text with curly braces, like "Total: {total}"',
            `I can't add ${rv_type_name(a)} and ${rv_type_name(b)}.`
        );
    rv_stop(w, null, `I can't add ${rv_type_name(a)} and ${rv_type_name(b)}.`);
}

function rv_sub(a, b, w) {
    if (typeof a === "number" && typeof b === "number") {
        const r = a - b;
        if (Number.isInteger(a) && Number.isInteger(b)) return Number.isSafeInteger(r) ? r + 0 : rv_whole(BigInt(a) - BigInt(b), w);
        return rv_dec(r);
    }
    if (rv_quick(a) && rv_quick(b)) return rv_dec(rv_raw(a) - rv_raw(b));
    if (!rv_is_number(a) || !rv_is_number(b)) {
        const own = rv_by_type("-", a, b);
        if (own) return rv_in_library(w, own, [a, b], null);
        rv_cant_do("-", a, b, w);
    }
    if (rv_is_whole(a) && rv_is_whole(b)) return rv_whole(rv_big(a) - rv_big(b), w);
    return rv_dec(rv_as_double(a) - rv_as_double(b));
}

function rv_mul(a, b, w) {
    if (typeof a === "number" && typeof b === "number") {
        const r = a * b;
        if (Number.isInteger(a) && Number.isInteger(b)) return Number.isSafeInteger(r) ? r + 0 : rv_whole(BigInt(a) * BigInt(b), w);
        return rv_dec(r);
    }
    if (rv_quick(a) && rv_quick(b)) return rv_dec(rv_raw(a) * rv_raw(b));
    if (!rv_is_number(a) || !rv_is_number(b)) {
        const own = rv_by_type("*", a, b);
        if (own) return rv_in_library(w, own, [a, b], null);
        rv_cant_do("*", a, b, w);
    }
    if (rv_is_whole(a) && rv_is_whole(b)) return rv_whole(rv_big(a) * rv_big(b), w);
    return rv_dec(rv_as_double(a) * rv_as_double(b));
}

// 7 / 2 is 3.5, and 6 / 2 is the whole number 3.
function rv_div(a, b, w) {
    if (!rv_is_number(a) || !rv_is_number(b)) {
        const own = rv_by_type("/", a, b);
        if (own) return rv_in_library(w, own, [a, b], null);
        rv_cant_do("/", a, b, w);
    }
    if (rv_as_double(b) === 0) rv_stop(w, null, "I can't divide by zero.");
    if (typeof a === "number" && typeof b === "number" && Number.isInteger(a) && Number.isInteger(b)) {
        if (a % b === 0) return a / b + 0;
        return rv_dec(a / b);
    }
    if (rv_is_whole(a) && rv_is_whole(b)) {
        const x = rv_big(a),
            y = rv_big(b);
        if (y === -1n && x === RV_MIN) rv_too_big(w);
        if (x % y === 0n) return rv_whole(x / y, w);
        return rv_dec(Number(x) / Number(y));
    }
    return rv_dec(rv_as_double(a) / rv_as_double(b));
}

// The remainder takes the sign of the divisor: -7 % 3 is 2.
function rv_rem(a, b, w) {
    if (typeof a === "number" && typeof b === "number" && Number.isInteger(a) && Number.isInteger(b) && b !== 0) {
        let r = a % b;
        if (r !== 0 && r < 0 !== b < 0) r += b;
        return r + 0;
    }
    if (!rv_is_number(a) || !rv_is_number(b)) {
        const own = rv_by_type("%", a, b);
        if (own) return rv_in_library(w, own, [a, b], null);
        rv_cant_do("%", a, b, w);
    }
    if (rv_as_double(b) === 0) rv_stop(w, null, "I can't divide by zero.");
    if (rv_is_whole(a) && rv_is_whole(b)) {
        const x = rv_big(a),
            y = rv_big(b);
        if (y === -1n) return 0;
        let r = x % y;
        if (r !== 0n && r < 0n !== y < 0n) r += y;
        return rv_whole(r, w);
    }
    const x = rv_as_double(a),
        y = rv_as_double(b);
    let r = x % y;
    if (r !== 0 && r < 0 !== y < 0) r += y;
    return rv_dec(r);
}

function rv_neg(a, w) {
    if (typeof a === "number") return Number.isInteger(a) ? 0 - a : -a;
    if (typeof a === "bigint") return rv_whole(-a, w);
    if (a instanceof RvDec) return new RvDec(-a.v);
    const own = rv_by_type("-", a, null);
    if (own) return rv_in_library(w, own, [0, a], null);
    rv_stop(w, null, `I can't make ${rv_type_name(a)} negative.`);
}

// A list can hold itself, so it could be compared for ever. Pairs of values
// more than 100 deep are kept, and a pair met before needs no second look:
// two values are equal when no pair inside them differs.
class RvPairsSeen {
    constructor() {
        this.of = null;
    }
    met(a, b, keep) {
        if (this.of?.get(a)?.has(b)) return true;
        if (!keep) return false;
        this.of ??= new Map();
        if (!this.of.has(a)) this.of.set(a, new Set());
        this.of.get(a).add(b);
        return false;
    }
}

// A number for comparing: JavaScript compares a BigInt with a plain number
// exactly, also past 2^53.
const rv_exact = (v) => (v instanceof RvDec ? v.v : v);

function rv_equal(a, b) {
    if (typeof a === "number" && typeof b === "number") return a === b;
    if (typeof a === "string" || typeof b === "string") return a === b;
    return rv_equal_inside(a, b, new RvPairsSeen(), 0);
}

function rv_equal_inside(a, b, seen, depth) {
    if (typeof a === "number" && typeof b === "number") return a === b;
    if (rv_is_number(a) && rv_is_number(b)) {
        if (rv_is_whole(a) && rv_is_whole(b)) return rv_big(a) === rv_big(b);
        return rv_exact(a) == rv_exact(b);
    }
    const ta = typeof a,
        tb = typeof b;
    if (ta !== tb) return false;
    if (ta !== "object") return a === b;
    if (a === null || b === null) return a === b;
    if ((depth > 100 || seen.of) && seen.met(a, b, depth > 100)) return true;
    if (a instanceof RvList) {
        if (!(b instanceof RvList) || a.items.length !== b.items.length) return false;
        for (let i = 0; i < a.items.length; i++) if (!rv_equal_inside(a.items[i], b.items[i], seen, depth + 1)) return false;
        return true;
    }
    if (a instanceof RvDict) {
        if (!(b instanceof RvDict) || a.size !== b.size) return false;
        for (const [key, value] of a.pairs()) {
            const other = b.get(rv_key_tag(key));
            if (other === undefined || !rv_equal_inside(value, other, seen, depth + 1)) return false;
        }
        return true;
    }
    if (a instanceof RvResult) return b instanceof RvResult && a.ok === b.ok && rv_equal_inside(a.value, b.value, seen, depth + 1);
    if (a instanceof RvRecord) {
        if (!(b instanceof RvRecord) || a.type !== b.type) return false;
        for (let i = 0; i < a.fields.length; i++) if (!rv_equal_inside(a.fields[i], b.fields[i], seen, depth + 1)) return false;
        return true;
    }
    if (a instanceof RvHandle) return b instanceof RvHandle && a.object === b.object;
    return a === b;
}

// Compare two values for ordering: -1, 0 or 1, or undefined if they can't
// be compared.
// Lists more than 1000 deep have no order: one of them holds itself.
function rv_order(a, b, depth = 0) {
    if (typeof a === "number" && typeof b === "number" && a === a && b === b) return a > b ? 1 : a < b ? -1 : 0;
    if (rv_is_number(a) && rv_is_number(b)) {
        if (rv_is_whole(a) && rv_is_whole(b)) {
            const x = rv_big(a),
                y = rv_big(b);
            return x > y ? 1 : x < y ? -1 : 0;
        }
        const x = rv_as_double(a),
            y = rv_as_double(b);
        // nan has no place among numbers, but a sort has to put it
        // somewhere: after all of them.
        if (x !== x || y !== y) return (x !== x ? 1 : 0) - (y !== y ? 1 : 0);
        const p = rv_exact(a),
            q = rv_exact(b);
        return p > q ? 1 : p < q ? -1 : 0;
    }
    if (typeof a === "string" && typeof b === "string") return rv_text_order(a, b);
    if (a instanceof RvList && b instanceof RvList && depth < 1000) {
        const n = Math.min(a.items.length, b.items.length);
        for (let i = 0; i < n; i++) {
            if (rv_equal(a.items[i], b.items[i])) continue;
            return rv_order(a.items[i], b.items[i], depth + 1);
        }
        return a.items.length > b.items.length ? 1 : a.items.length < b.items.length ? -1 : 0;
    }
    return undefined;
}

// The two values, maybe inside lists, that couldn't be put in order.
function rv_orderless(a, b) {
    for (let depth = 0; a instanceof RvList && b instanceof RvList && depth < 1000; depth++) {
        const n = Math.min(a.items.length, b.items.length);
        let i = 0;
        while (i < n && rv_equal(a.items[i], b.items[i])) i++;
        if (i === n) break;
        [a, b] = [a.items[i], b.items[i]];
    }
    return [a, b];
}

// Why a list can't be put in order: two kinds of values, or one with no order.
function rv_no_order(a, b, kinds) {
    [a, b] = rv_orderless(a, b);
    const [one, other] = [rv_type_name(a), rv_type_name(b)];
    // Lists still: one holds itself.
    return one === other && !(a instanceof RvList) ? `there's no order for ${one}` : kinds;
}

// nan isn't less than, more than or equal to anything.
const rv_is_nan = (v) => rv_is_number(v) && Number.isNaN(rv_as_double(v));

function rv_compare(a, b, op, w) {
    const c = rv_order(a, b);
    if (c === undefined && a instanceof RvList && b instanceof RvList) {
        const [one, other] = rv_orderless(a, b).map(rv_type_name);
        rv_stop(w, null, `I can't compare these lists using ${op}, because one has ${one} where the other has ${other}.`);
    }
    if (c === undefined) rv_stop(w, null, `I can't compare ${rv_type_name(a)} with ${rv_type_name(b)} using ${op}.`);
    return c;
}

function rv_less(a, b, w) {
    if (rv_quick(a) && rv_quick(b)) {
        const x = rv_raw(a),
            y = rv_raw(b);
        if (x === x && y === y) return x < y;
    }
    return rv_compare(a, b, "<", w) < 0 && !rv_is_nan(b);
}
function rv_less_eq(a, b, w) {
    if (rv_quick(a) && rv_quick(b)) {
        const x = rv_raw(a),
            y = rv_raw(b);
        if (x === x && y === y) return x <= y;
    }
    return rv_compare(a, b, "<=", w) <= 0 && !rv_is_nan(b);
}
function rv_greater(a, b, w) {
    if (rv_quick(a) && rv_quick(b)) {
        const x = rv_raw(a),
            y = rv_raw(b);
        if (x === x && y === y) return x > y;
    }
    return rv_compare(a, b, ">", w) > 0 && !rv_is_nan(a);
}
function rv_greater_eq(a, b, w) {
    if (rv_quick(a) && rv_quick(b)) {
        const x = rv_raw(a),
            y = rv_raw(b);
        if (x === x && y === y) return x >= y;
    }
    return rv_compare(a, b, ">=", w) >= 0 && !rv_is_nan(a);
}
const rv_eq = (a, b) => rv_equal(a, b);
const rv_not_eq = (a, b) => !rv_equal(a, b);

// A whole number from a number value (3.0 counts), or stop with
// `message` (with the value shown in place of its %s).
function rv_whole_of(v, w, message) {
    const n = rv_whole_or_undefined(v);
    if (n === undefined) rv_stop(w, null, message.replace("%s", rv_brief(v)));
    return n;
}

// ------------------------------------------------------------ lists and text

const RV_RANGE_MESSAGE = "a range like 1...5 needs whole numbers, but got %s.";

function rv_range(start, end, w) {
    const [s, step, count] = rv_range_count(start, end, w);
    if (count > 1000000000) rv_stop(w, null, "this range has more than a billion numbers in it.");
    const items = new Array(Number(count));
    let k = s;
    for (let i = 0; i < items.length; i++, k += step) items[i] = rv_norm(k);
    return new RvList(items);
}

// `for i in s...e`: [first, step, count]. They're plain numbers when both
// ends fit exactly (so every number between does too), and BigInts
// otherwise; rv_norm turns each one back into a Rove whole number.
function rv_range_count(start, end, w) {
    const s = rv_whole_of(start, w, RV_RANGE_MESSAGE);
    const e = rv_whole_of(end, w, RV_RANGE_MESSAGE);
    // A range counts up: none at all when the end is below the start.
    if (typeof s === "number" && typeof e === "number") return e >= s ? [s, 1, e - s + 1] : [s, 1, 0];
    const x = rv_big(s),
        y = rv_big(e);
    return y >= x ? [x, 1n, y - x + 1n] : [x, 1n, 0n];
}

const rv_norm = (k) => (typeof k === "number" ? k : rv_whole(k, RV_NOWHERE));

// What `for x in items` walks through: a copy of a list, the letters of
// some text, or a dictionary's keys.
function rv_iterate(items, w) {
    if (items instanceof RvList) return items.items.slice();
    if (typeof items === "string") return rv_chars(items);
    if (items instanceof RvDict) return items.walk();
    rv_stop(w, null, `for can only walk through a list, a range, text or a dictionary, not ${rv_type_name(items)}.`);
}

function rv_position(items, index, w, length) {
    if (!(items instanceof RvList) && typeof items !== "string")
        rv_stop(w, null, `only lists, text and dictionaries can be looked into with [ ], but this is ${rv_type_name(items)}.`);
    const i = rv_whole_or_undefined(index);
    if (i === undefined) rv_stop(w, null, `a position in [ ] must be a whole number, not ${rv_brief(index)}.`);
    const n = length;
    if (typeof i === "bigint" || i < -n || i >= n) {
        if (length === 0) rv_stop(w, null, `there's no item at position ${i}, because it's empty.`);
        if (length === 1)
            rv_stop(w, "positions start at 0, so the only item is at 0.", `there's no item at position ${i}. It has 1 item, at position 0.`);
        rv_stop(
            w,
            "positions start at 0, so the last one is length - 1.",
            `there's no item at position ${i}. It has ${length} items, at positions 0 to ${length - 1}.`
        );
    }
    return i < 0 ? i + n : i;
}

function rv_index(items, index, w) {
    if (items instanceof RvList) {
        if (typeof index === "number" && index >= 0 && index < items.items.length && Number.isInteger(index)) return items.items[index];
        return items.items[rv_position(items, index, w, items.items.length)];
    }
    if (typeof items === "string") {
        if (!rv_wide.test(items)) return items[rv_position(items, index, w, items.length)];
        const chars = Array.from(items);
        return chars[rv_position(items, index, w, chars.length)];
    }
    if (items instanceof RvDict) return rv_dict_get(items, index, w);
    rv_position(items, index, w, 0);
}

// `let` locks a list, and every list inside it, so its items stay the same.
function rv_lock(v) {
    if (v instanceof RvRecord && !v.locked) {
        v.locked = true;
        for (const f of v.fields) rv_lock(f);
    } else if (v instanceof RvDict && !v.locked) {
        v.locked = true;
        for (const value of v.values()) rv_lock(value);
    } else if (v instanceof RvList && !v.locked) {
        v.locked = true;
        for (const item of v.items) rv_lock(item);
    }
    return v;
}

const rv_can_change = (v) => v instanceof RvList || v instanceof RvDict || v instanceof RvRecord;

function rv_copy_with(v, seen, lock) {
    if (!rv_can_change(v) || v.locked === lock) return v;
    const done = seen.get(v);
    if (done) return done;
    let copy;
    if (v instanceof RvList) {
        copy = new RvList([]);
        seen.set(v, copy);
        copy.locked = lock;
        for (const item of v.items) copy.items.push(rv_copy_with(item, seen, lock));
    } else if (v instanceof RvDict) {
        copy = new RvDict([]);
        seen.set(v, copy);
        for (const [key, value] of v.pairs()) copy.put(key, rv_copy_with(value, seen, lock));
        copy.locked = lock;
    } else {
        copy = new RvRecord(v.type, []);
        seen.set(v, copy);
        copy.locked = lock;
        for (const f of v.fields) copy.fields.push(rv_copy_with(f, seen, lock));
    }
    if (lock) v.copied = rv_copies_now;
    return copy;
}

// `let checked = file.checked` takes a copy, so that nothing can change it. A
// loop often does that again and again, so the copies are remembered: until
// something they were made of changes, the next `let` gets the same one. What
// was copied has `copied` for that, and rv_may_change is asked before anything
// changes. Most copies are never asked for again, so only so many are kept,
// and one big value gets the room it needs.
const RV_MOST_COPIES = 1024;
let rv_copies = new Map();
let rv_copies_now = 1;
let rv_copies_most = 0; // what the biggest value took

function rv_forget_copies() {
    rv_copies = new Map();
    rv_copies_now++;
    rv_copies_most = 0;
}

// May this change? Not when it's locked. When a let has a copy of it, the next
// one needs a new copy.
function rv_may_change(v) {
    if (v.locked) return false;
    if (v.copied !== 0) {
        if (v.copied === rv_copies_now) rv_forget_copies();
        v.copied = 0;
    }
    return true;
}

// `let snapshot = xs` takes a locked copy, so xs itself can still change.
function rv_snapshot(v) {
    if (!rv_can_change(v) || v.locked) return v;
    const known = rv_copies.get(v);
    if (known) return known;
    if (rv_copies.size > RV_MOST_COPIES + rv_copies_most * 4) rv_forget_copies();
    const before = rv_copies.size;
    const copy = rv_copy_with(v, rv_copies, true);
    rv_copies_most = Math.max(rv_copies_most, rv_copies.size - before);
    return copy;
}

// `let sum = xs + ys` locks the new list, which nothing else holds, but its
// items may still be held by xs and ys, so those are copied.
function rv_lock_new(v) {
    if (!(v instanceof RvList)) return rv_snapshot(v);
    if (v.locked) return v;
    v.locked = true;
    for (let i = 0; i < v.items.length; i++) v.items[i] = rv_snapshot(v.items[i]);
    return v;
}

// A let list put into a var list or dictionary goes in as a copy that can change.
function rv_owned(v) {
    // Only lists, dictionaries and records have `locked`.
    return typeof v === "object" && v !== null && v.locked === true ? rv_unlocked(v) : v;
}

// `var ys = [a, b]`: the parts that were made with let become copies.
function rv_unlock_parts(v) {
    if (v instanceof RvRecord && !v.locked) for (let i = 0; i < v.fields.length; i++) v.fields[i] = rv_owned(v.fields[i]);
    if (v instanceof RvList) for (let i = 0; i < v.items.length; i++) v.items[i] = rv_owned(v.items[i]);
    if (v instanceof RvDict) v.change(rv_owned);
    return v;
}

// `var ys = xs` of a let list takes a copy that can change.
function rv_unlocked(v) {
    if (!rv_can_change(v) || !v.locked) return v;
    return rv_copy_with(v, new Map(), false);
}

// ------------------------------------------------------------ records

// The only words a text can be, from `plain | primary`.
class RvWords {
    constructor(words) {
        this.words = words;
    }
}

// What is in a list, from `list of Message` in a `dict`.
class RvListOf {
    constructor(of) {
        this.of = of;
    }
}

const rv_all_words = new Map();

// The same words each time they're asked for. `written`: "a", "b"
function rv_words(written) {
    let k = rv_all_words.get(written);
    if (!k) rv_all_words.set(written, (k = new RvWords(JSON.parse(`[${written}]`))));
    return k;
}

function rv_kind_word(k) {
    if (k instanceof RvWords) {
        const last = k.words.length - 1;
        const said = last ? `${k.words.slice(0, last).join(", ")} or ${k.words[last]}` : k.words[0];
        return `one of ${said}`;
    }
    if (Array.isArray(k)) return rv_kind_word(k[0]);
    if (k instanceof RvListOf) return "a list";
    switch (k) {
        case "number":
            return "a number";
        case "text":
            return "text";
        case "bool":
            return "a true/false value";
        case "list":
            return "a list";
        case "dict":
            return "a dictionary";
        case "function":
            return "a function";
        case "any":
            return "a value";
    }
    return k.described;
}

function rv_fits_kind(v, k) {
    if (Array.isArray(k)) return v === null || rv_fits_kind(v, k[0]); // it starts as nothing
    switch (k) {
        case "number":
            return rv_is_number(v);
        case "text":
            return typeof v === "string";
        case "bool":
            return typeof v === "boolean";
        case "list":
            return v instanceof RvList;
        case "dict":
            return v instanceof RvDict;
        case "function":
            return v instanceof RvFunc;
        case "any":
            return true;
    }
    if (k instanceof RvWords) return k.words.includes(v);
    if (k instanceof RvListOf) return v instanceof RvList;
    if (k.is_dict) return v instanceof RvDict && k.fields.every((name, i) => rv_fits_key(v, name, k.kinds[i]));
    return v === null || (v instanceof RvRecord && v.type === k);
}

// That key is there, and holds what it says. A dictionary inside this one is
// looked at where it's used itself.
function rv_fits_key(d, name, kind) {
    const value = d.get(name);
    if (value === undefined) return false;
    const [one, maybe] = Array.isArray(kind) ? [kind[0], true] : [kind, false];
    return one.is_dict ? value instanceof RvDict || (maybe && value === null) : rv_fits_kind(value, kind);
}

// What's wrong with a dictionary that doesn't fit, to go after the
// dictionary itself in a report.
function rv_why_not(v, k) {
    if (Array.isArray(k)) k = k[0];
    if (!k.is_dict || !(v instanceof RvDict)) return "";
    const i = k.fields.findIndex((name, i) => !rv_fits_key(v, name, k.kinds[i]));
    if (v.get(k.fields[i]) === undefined) return `, which has no "${k.fields[i]}"`;
    return `, where ${k.fields[i]} should be ${rv_kind_word(k.kinds[i])}`;
}

// Why a value can't be used.
class RvMisfit {
    constructor(why) {
        this.why = why;
    }
}

// Deeper than anything written by hand, and no danger to the stack.
const RV_MOST_PARTS = 500;

// `v` as a value of kind `k`: a dictionary with only the keys that its `dict`
// lists, or a value of a `type` made from a dictionary, and the same for
// what's inside it. `part`: where it is, like `messages[2].role`. When it
// doesn't fit, an RvMisfit.
function rv_make_fit(v, k, part, depth, w) {
    if (depth > RV_MOST_PARTS) return new RvMisfit("this goes too deep");
    if (Array.isArray(k)) {
        if (v === null) return v;
        k = k[0];
    }
    const from_dict = k instanceof RvType && !(v instanceof RvRecord && v.type === k);
    if (from_dict ? !(v instanceof RvDict) : !rv_fits_kind(v, k))
        return new RvMisfit(`${part || "this"} should be ${rv_kind_word(k)}, but it's ${rv_brief(v)}`);
    if (from_dict) {
        const made = k.is_dict ? new RvDict([]) : null;
        const fields = [];
        for (let i = 0; i < k.fields.length; i++) {
            const name = k.fields[i];
            const at = part ? `${part}.${name}` : name;
            let value = v.get(name);
            if (value === undefined) {
                if (k.defaults && k.defaults[i] === "1") continue;
                if (!Array.isArray(k.kinds[i])) return new RvMisfit(`${at} is missing`);
                value = null;
            } else {
                value = rv_make_fit(value, k.kinds[i], at, depth + 1, w);
                if (value instanceof RvMisfit) return value;
            }
            if (made) made.put(name, value);
            else fields[i] = value;
        }
        return made || k.make(fields, w);
    }
    if (k instanceof RvListOf) {
        const items = [];
        for (let i = 0; i < v.items.length; i++) {
            const value = rv_make_fit(v.items[i], k.of, `${part}[${i}]`, depth + 1, w);
            if (value instanceof RvMisfit) return value;
            items.push(value);
        }
        return new RvList(items);
    }
    return rv_owned(v);
}

// `Message.from(value)`: ok(message), or err("title is missing"). `list`: a
// whole list of them, `Message.list_from(value)`.
function rv_from_outside(v, t, list, w) {
    const made = rv_make_fit(v, list ? new RvListOf(t) : t, "", 0, w);
    return made instanceof RvMisfit ? rv_err(made.why) : rv_ok(made);
}

// A value for a name that says what it holds, like `let price: number = x`.
function rv_keeps_kind(v, k, name, w) {
    if (!rv_fits_kind(v, k))
        rv_stop(w, null, `${name} should be ${rv_kind_word(k)}, but it was given ${rv_brief(v)}${rv_why_not(v, k)}.`);
    return v;
}

// A value that isn't the kind a function's parameter says it takes. The
// report points at the call, when that's known.
function rv_wrong_kind(name, param, k, v, from, w) {
    rv_broke = "needs";
    rv_broke_depth = rv_depth;
    rv_broke_kind = true;
    rv_stop(from ? from : w, null, `${name} needs ${rv_kind_word(k)} for ${param}, but it was given ${rv_brief(v)}${rv_why_not(v, k)}.`);
}

// A new record; every field's value is checked against its kind.
function rv_record_new(t, values, w) {
    for (let i = 0; i < t.fields.length; i++)
        if (!rv_fits_kind(values[i], t.kinds[i]))
            rv_stop(
                w,
                null,
                `${t.name}'s ${t.fields[i]} should be ${rv_kind_word(t.kinds[i])}, but it was given ${rv_brief(values[i])}${rv_why_not(values[i], t.kinds[i])}.`
            );
    return new RvRecord(t, values);
}

function rv_no_field(v, name, w) {
    if (v instanceof RvRecord) rv_stop(w, null, `${v.type.described} doesn't have a field called "${name}".`);
    if (v instanceof RvTask)
        rv_stop(w, "wait for its answer first, in brackets: (await task).name", `a task doesn't have anything called ".${name}".`);
    const counts = ["len", "size", "count"].includes(name) && (v instanceof RvList || typeof v === "string");
    rv_stop(
        w,
        counts ? "lists, text and dictionaries have .length" : null,
        `${rv_type_name(v)} doesn't have anything called ".${name}".`
    );
}

// `row.total` is row["total"] when row is a dictionary.
function rv_dict_field(v, name, w) {
    const value = v.get(name);
    if (value !== undefined) return value;
    if (name === "keys" || name === "values" || name === "items")
        rv_stop(w, `to get all of them, add (), like d.${name}()`, `there's no key "${name}" in this dictionary.`);
    rv_no_key(v, name, w);
}

// The same for a field that most likely is in place `i` of a `t`.
function rv_field_at(v, t, i, name, w) {
    return v instanceof RvRecord && v.type === t ? v.fields[i] : rv_get_field(v, name, w);
}

function rv_set_field_at(v, t, i, name, value, w) {
    if (v instanceof RvRecord && v.type === t && typeof value === "number" && rv_may_change(v)) v.fields[i] = value;
    else rv_set_field(v, name, value, w);
}

function rv_get_field(v, name, w) {
    if (v instanceof RvDict) return rv_dict_field(v, name, w);
    const i = v instanceof RvRecord ? v.type.fields.indexOf(name) : -1;
    if (i < 0) rv_no_field(v, name, w);
    return v.fields[i];
}

function rv_set_field(v, name, value, w) {
    if (v instanceof RvDict) {
        rv_dict_put(rv_changeable_dict(v, w), name, rv_owned(value));
        return;
    }
    const i = v instanceof RvRecord ? v.type.fields.indexOf(name) : -1;
    if (i < 0) rv_no_field(v, name, w);
    const t = v.type;
    if (!rv_may_change(v))
        rv_stop(w, "if it needs to change, make it with var instead of let.", `this ${t.name} was made with let, so its fields can't change.`);
    if (!rv_fits_kind(value, t.kinds[i]))
        rv_stop(w, null, `${t.name}'s ${t.fields[i]} should be ${rv_kind_word(t.kinds[i])}, but it was given ${rv_brief(value)}${rv_why_not(value, t.kinds[i])}.`);
    v.fields[i] = rv_owned(value);
}

const rv_is_type = (v, t) => v instanceof RvRecord && v.type === t;

// ------------------------------------------------------------ match

function rv_in_range(v, low, high) {
    if (!rv_is_number(v) || rv_is_nan(v)) return false;
    const a = rv_order(low, v),
        b = rv_order(v, high);
    return (a === undefined || a <= 0) && (b === undefined || b <= 0);
}

const rv_is_list_of = (v, n, more) => v instanceof RvList && (more ? v.items.length >= n : v.items.length === n);

function rv_list_rest(list, k) {
    const rest = new RvList(list.items.slice(k));
    rest.locked = list.locked;
    return rest;
}

function rv_no_match(v, w) {
    rv_stop(w, "add a case for it, or one that fits everything else:  _ => ...", `no case in this match fits ${rv_brief(v)}.`);
}

function rv_set_index(items, index, value, w) {
    if (typeof items === "string") rv_stop(w, "build new text instead, with + or {}", "text can't be changed one letter at a time.");
    if (items instanceof RvDict) {
        rv_check_key(index, w);
        rv_dict_put(rv_changeable_dict(items, w), index, rv_owned(value));
        return;
    }
    if (!(items instanceof RvList)) rv_position(items, index, w, 0);
    if (!rv_may_change(items)) rv_stop(w, RV_LOCKED_FIX, "this list was made with let, so its items can't change.");
    items.items[rv_position(items, index, w, items.items.length)] = rv_owned(value);
}

function rv_length(v, w) {
    if (v instanceof RvRecord) return rv_get_field(v, "length", w);
    if (v instanceof RvList) return v.items.length;
    if (v instanceof RvDict) return v.size;
    if (typeof v === "string") return rv_char_count(v);
    if (v instanceof RvTask) rv_no_field(v, "length", w);
    rv_stop(w, null, `${rv_type_name(v)} doesn't have anything called ".length".`);
}

// ------------------------------------------------------------ methods

function rv_no_method(target, name, w) {
    rv_stop(w, null, `${rv_type_name(target)} doesn't have an action called ".${name}()".`);
}

// `thing.name(...)` on a record calls the function kept in its field.
function rv_field_call(target, name, args, w) {
    return rv_call(rv_get_field(target, name, w), args, w);
}

// `cart.add(a, b)`, where add with two values can only be a field's.
function rv_action_field(target, name, w) {
    if (target instanceof RvRecord) return rv_get_field(target, name, w);
    rv_stop(w, null, `${rv_type_name(target)} has no ".${name}()" that takes this many values.`);
}

function rv_m_add(target, value, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "add", [value], w);
    if (!(target instanceof RvList)) rv_stop(w, null, `${rv_type_name(target)} doesn't have an action called ".add()".`);
    if (!rv_may_change(target)) rv_stop(w, RV_LOCKED_FIX, "this list was made with let, so nothing can be added to it.");
    target.items.push(rv_owned(value));
    return null;
}

function rv_m_contains(target, value, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "contains", [value], w);
    if (target instanceof RvList) {
        for (const item of target.items) if (rv_equal(item, value)) return true;
        return false;
    }
    if (target instanceof RvDict) {
        rv_check_key(value, w);
        return rv_dict_find(target, value) !== undefined;
    }
    if (typeof target === "string") {
        if (typeof value !== "string") rv_stop(w, null, "text can only contain other text.");
        return target.includes(value);
    }
    rv_stop(w, null, `${rv_type_name(target)} doesn't have an action called ".contains()".`);
}

function rv_m_case(target, upper, w) {
    if (typeof target !== "string")
        rv_stop(w, null, `${rv_type_name(target)} doesn't have an action called ".${upper ? "upper" : "lower"}()".`);
    // Character by character, for every language, as C's towupper does:
    // only "ß" turns into two letters.
    let out = "";
    for (const ch of target) {
        if (upper && ch === "ß") {
            out += "SS";
            continue;
        }
        // The capital I with a dot (Turkish) is an i with a loose dot to JavaScript.
        const changed = upper ? ch.toUpperCase() : ch === "\u0130" ? "i" : ch.toLowerCase();
        out += Array.from(changed).length === 1 ? changed : ch;
    }
    return out;
}

function rv_m_upper(target, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "upper", [], w);
    return rv_m_case(target, true, w);
}
function rv_m_lower(target, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "lower", [], w);
    return rv_m_case(target, false, w);
}

function rv_changeable_list(target, name, w) {
    if (!(target instanceof RvList)) rv_no_method(target, name, w);
    if (!rv_may_change(target)) rv_stop(w, RV_LOCKED_FIX, "this list was made with let, so it can't change.");
    return target;
}

function rv_m_pop(target, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "pop", [], w);
    const l = rv_changeable_list(target, "pop", w);
    if (l.items.length === 0)
        rv_stop(w, "check .length first, or that the list isn't [].", "this list is empty, so .pop() has nothing to take.");
    return l.items.pop();
}

function rv_m_remove(target, value, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "remove", [value], w);
    if (target instanceof RvDict) return rv_dict_remove(target, value, w);
    const l = rv_changeable_list(target, "remove", w);
    for (let i = 0; i < l.items.length; i++) {
        if (rv_equal(l.items[i], value)) {
            l.items.splice(i, 1);
            return null;
        }
    }
    rv_stop(w, "check with .contains() first.", `this list doesn't have ${rv_brief(value)} in it, so it can't be removed.`);
}

function rv_dict_target(target, name, w) {
    if (!(target instanceof RvDict)) rv_no_method(target, name, w);
    return target;
}

function rv_m_get(target, key, otherwise, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "get", [key, otherwise], w);
    const d = rv_dict_target(target, "get", w);
    rv_check_key(key, w);
    const value = rv_dict_find(d, key);
    return value === undefined ? otherwise : value;
}

function rv_m_keys(target, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "keys", [], w);
    const d = rv_dict_target(target, "keys", w);
    return new RvList(d.keys());
}

function rv_m_values(target, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "values", [], w);
    const d = rv_dict_target(target, "values", w);
    return new RvList(d.values());
}

function rv_m_items(target, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "items", [], w);
    const d = rv_dict_target(target, "items", w);
    return new RvList(Array.from(d.pairs(), (pair) => new RvList([pair[0], pair[1]])));
}

function rv_text_arg(v, method, w) {
    if (typeof v !== "string") rv_stop(w, null, `.${method}() needs text, but got ${rv_type_name(v)}.`);
    return v;
}

function rv_m_find(target, value, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "find", [value], w);
    if (target instanceof RvList) {
        for (let i = 0; i < target.items.length; i++) if (rv_equal(target.items[i], value)) return i;
        return null;
    }
    if (typeof target !== "string") rv_no_method(target, "find", w);
    const at = target.indexOf(rv_text_arg(value, "find", w));
    return at < 0 ? null : rv_char_count(target.slice(0, at));
}

function rv_slice_position(index, count, method, w) {
    const whole = rv_whole_or_undefined(index);
    if (whole === undefined) rv_stop(w, null, `.${method}() needs whole numbers for positions, but got ${rv_brief(index)}.`);
    if (typeof whole === "bigint") return whole < 0n ? 0 : count;
    const i = whole < 0 ? count + whole : whole;
    return i < 0 ? 0 : i > count ? count : i;
}

function rv_m_slice(target, from, to, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "slice", [from, to], w);
    if (target instanceof RvList) {
        const n = target.items.length;
        const a = rv_slice_position(from, n, "slice", w),
            b = rv_slice_position(to, n, "slice", w);
        return new RvList(b > a ? target.items.slice(a, b) : []);
    }
    if (typeof target !== "string") rv_no_method(target, "slice", w);
    const chars = rv_wide.test(target) ? Array.from(target) : null;
    const count = chars ? chars.length : target.length;
    const a = rv_slice_position(from, count, "slice", w),
        b = rv_slice_position(to, count, "slice", w);
    if (b <= a) return "";
    return chars ? chars.slice(a, b).join("") : target.slice(a, b);
}

// `xs.slice(2)`: from there to the end.
function rv_m_slice_from(target, from, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "slice", [from], w);
    return rv_m_slice(target, from, Number.MAX_SAFE_INTEGER, w);
}

// Positions count bytes. JavaScript's text is made of whole characters, so
// it can't hold a part of one, as C's can.
function rv_m_slice_bytes(target, from, to, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "slice_bytes", [from, to], w);
    if (typeof target !== "string") rv_no_method(target, "slice_bytes", w);
    const bytes = rv_utf8.encode(target);
    const a = rv_slice_position(from, bytes.length, "slice_bytes", w),
        b = rv_slice_position(to, bytes.length, "slice_bytes", w);
    if (b <= a) return "";
    try {
        return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes.subarray(a, b));
    } catch {
        rv_stop(w, "use .bytes(), which gives the numbers.", ".slice_bytes() would cut a character in half, and text can't hold half a character in JavaScript.");
    }
}

function rv_m_slice_bytes_from(target, from, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "slice_bytes", [from], w);
    return rv_m_slice_bytes(target, from, Number.MAX_SAFE_INTEGER, w);
}

// Each byte as a number from 0 to 255.
function rv_m_is_text(target, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "is_text", [], w);
    if (typeof target !== "string") rv_no_method(target, "is_text", w);
    return !/[\0\ufffd]/.test(target);
}

function rv_m_bytes(target, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "bytes", [], w);
    if (typeof target !== "string") rv_no_method(target, "bytes", w);
    return new RvList(Array.from(rv_utf8.encode(target)));
}

function rv_m_starts_with(target, part, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "starts_with", [part], w);
    if (typeof target !== "string") rv_no_method(target, "starts_with", w);
    return target.startsWith(rv_text_arg(part, "starts_with", w));
}

function rv_m_ends_with(target, part, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "ends_with", [part], w);
    if (typeof target !== "string") rv_no_method(target, "ends_with", w);
    return target.endsWith(rv_text_arg(part, "ends_with", w));
}

function rv_m_replace(target, old, new_text, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "replace", [old, new_text], w);
    if (typeof target !== "string") rv_no_method(target, "replace", w);
    rv_text_arg(old, "replace", w);
    rv_text_arg(new_text, "replace", w);
    if (old.length === 0) rv_stop(w, null, '.replace() needs some text to look for, not "".');
    return target.split(old).join(new_text);
}

const rv_is_space = (c) => c === " " || c === "\t" || c === "\n" || c === "\r";

function rv_m_trim(target, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "trim", [], w);
    if (typeof target !== "string") rv_no_method(target, "trim", w);
    return target.replace(/^[ \t\n\r]+|[ \t\n\r]+$/g, "");
}

function rv_m_split(target, sep, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "split", [sep], w);
    if (typeof target !== "string") rv_no_method(target, "split", w);
    rv_text_arg(sep, "split", w);
    if (sep.length === 0)
        rv_stop(w, "to go through each character, use: for c in text", '.split() needs something to split at, not "".');
    return new RvList(target.split(sep));
}

function rv_m_words(target, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "words", [], w);
    if (typeof target !== "string") rv_no_method(target, "words", w);
    return new RvList(target.split(/[ \t\n\r]+/).filter((p) => p.length > 0));
}

// Lines, without their "\n" (or "\r\n"). A last empty line isn't one.
function rv_lines_of(s) {
    const out = [];
    let start = 0;
    const n = s.length;
    for (let i = 0; i <= n; i++) {
        if (i === n || s[i] === "\n") {
            if (i === n && start === n) break;
            const end = i > start && s[i - 1] === "\r" ? i - 1 : i;
            out.push(s.slice(start, end));
            start = i + 1;
        }
    }
    return new RvList(out);
}

function rv_m_lines(target, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "lines", [], w);
    if (typeof target !== "string") rv_no_method(target, "lines", w);
    return rv_lines_of(target);
}

function rv_m_repeat(target, times, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "repeat", [times], w);
    if (typeof target !== "string") rv_no_method(target, "repeat", w);
    if (!(typeof times === "bigint" || (typeof times === "number" && Number.isInteger(times))) || times < 0)
        rv_stop(w, null, `.repeat() needs a whole number that's 0 or more, but got ${rv_brief(times)}.`);
    const bytes = rv_byte_length(target);
    if (bytes > 0 && times > Math.floor(2 ** 32 / bytes))
        rv_stop(w, null, `that would make text too long to keep (${times} copies).`);
    return target.repeat(Number(times));
}

// Patterns are regular expressions, like "[0-9]+" or "(yes|no)", with
// \d \w \s and their opposites. rove.c reads and runs them itself, to the
// same rules as JavaScript's own, once classes like [:digit:] are spelled
// its way.
const rv_patterns = new Map();
const RV_POSIX_CLASSES = {
    alnum: "\\p{Alphabetic}\\p{N}",
    alpha: "\\p{Alphabetic}",
    digit: "0-9",
    lower: "\\p{Ll}",
    upper: "\\p{Lu}",
    space: "\\s",
    punct: "!-\\/:-@\\[-`{-~",
    xdigit: "0-9A-Fa-f",
    blank: " \\t",
    cntrl: "\\x00-\\x1f\\x7f",
    print: "\\x20-\\x7e\\u00a0-\\u{10ffff}",
    graph: "\\x21-\\x7e\\u00a1-\\u{10ffff}",
};

// What is wrong with a pattern, or "" when nothing is known to be: the same
// as rv_pattern_trouble in rove.c, which says more.
function rv_pattern_trouble(p) {
    const plain = (c) => c !== undefined && /[A-Za-z0-9]/.test(c);
    let open = 0;
    let before = "nothing"; // what a * or + here would repeat
    // What's wrong with the \ at i, if anything is.
    const escape = (i, set) => {
        if (i + 1 === p.length) return ": it ends with a \\, which needs something after it";
        const c = p[i + 1];
        const digits = c === "x" ? 2 : c === "u" ? 4 : 0;
        if (digits && !new RegExp(`^[0-9A-Fa-f]{${digits}}`).test(p.slice(i + 2)))
            return `: \\${c} needs ${digits} of 0-9 and a-f after it, like \\${digits === 2 ? "x7f" : "u00e9"}`;
        if (plain(c) && !(set ? "dDwWsSntrfv0xu" : "dDwWsSntrfv0xubB123456789").includes(c)) {
            const meant = c === "A" ? ". For the start of the text, write ^" : "Zz".includes(c) ? ". For the end of the text, write $" : "";
            return `: \\${c} doesn't mean anything here${meant}`;
        }
        return "";
    };
    for (let i = 0; i < p.length; i++) {
        const c = p[i];
        if (c === "\\") {
            const wrong = escape(i, false);
            if (wrong) return wrong;
            i++;
            if (p[i] === "b" || p[i] === "B") {
                before = "nothing";
                continue;
            }
        } else if (c === "[") {
            i++;
            if (p[i] === "^") i++;
            const start = i;
            while (i < p.length && (p[i] !== "]" || i === start)) {
                const named = p.startsWith("[:", i) ? p.indexOf(":]", i + 2) : -1;
                if (named > 0) i = named + 1; // like [:alpha:]
                else if (p[i] === "\\") {
                    const wrong = escape(i, true);
                    if (wrong) return wrong;
                    i++;
                } else if (plain(p[i]) && p[i + 1] === "-" && plain(p[i + 2]) && p[i] > p[i + 2])
                    return `: ${p.slice(i, i + 3)} is the wrong way round`;
                i++;
            }
            if (i >= p.length) return ": a [ is never closed with a ]";
        } else if (c === "(" || c === "|" || c === "^" || c === "$") {
            if (c === "(") open++;
            if (c === "(" && p.startsWith("?:", i + 1)) i += 2; // a group that \1 doesn't count
            else if (c === "(" && p[i + 1] === "?")
                return ": (? isn't something patterns here can do. Only (?: ) is, and a plain ( ) groups";
            before = "nothing";
            continue;
        } else if (c === ")") {
            if (open-- === 0) return ": a ) has no ( before it. To look for a ), write [)]";
        } else if ("*+?{".includes(c)) {
            if (c === "{") {
                const count = /^\{[0-9,]+\}/.exec(p.slice(i));
                if (!count) return ": a { needs a count, like {3} or {1,3}. To look for a {, write [\\{]";
                i += count[0].length - 1;
            }
            if (before === "nothing") return `: there's nothing before the ${c} for it to repeat`;
            if (before === "repeated") return `: the ${c} comes after something that already repeats`;
            before = "repeated";
            continue;
        }
        before = "something";
    }
    return open > 0 ? ": a ( is never closed with a )" : "";
}

// Inside [ ], what \W takes: all but the letters, digits and _.
const RV_NOT_WORD = "\\p{M}\\p{Pd}\\p{Ps}\\p{Pe}\\p{Pi}\\p{Pf}\\p{Po}\\u203f\\u2040\\u2054\\ufe33\\ufe34\\ufe4d-\\ufe4f\\uff3f\\p{S}\\p{Z}\\p{C}";

const RV_WORD = `[${RV_POSIX_CLASSES.alnum}_]`;
const RV_EDGE = `(?:(?<=${RV_WORD})(?!${RV_WORD})|(?<!${RV_WORD})(?=${RV_WORD}))`;
const RV_NOT_EDGE = `(?:(?<=${RV_WORD})(?=${RV_WORD})|(?<!${RV_WORD})(?!${RV_WORD}))`;

// JavaScript's own way to run a pattern tries every way to fit it, and for
// some patterns, like (a+)+, that's more than anyone can wait for. Those are
// run here, as in rove.c: a step that was tried at a place isn't tried there
// again, so the time grows with the text and no faster.
//
// A step is [kind, ...]. Places to go to are counted from the step.
const RV_P_ONE = 0, // [, fits]: a character that fits
    RV_P_RUN = 1, // [, fits, least, most]: as many as there are
    RV_P_SPLIT = 2, // [, first, then]: try one way, then the other
    RV_P_JUMP = 3,
    RV_P_HERE = 4, // [, expression]: something about this place, like ^
    RV_P_DONE = 5,
    RV_P_MARK = 6, // [, number]: keep where this is, for RV_P_MOVED
    RV_P_MOVED = 7; // [, number]: only go on if something was taken since

// Most patterns have few steps. Past this, JavaScript runs it.
const RV_PATTERN_STEPS = 20000;

// The steps of a pattern that's written for JavaScript, or null for one with
// a \1, which depends on more than the place.
class RvSteps {
    constructor(source) {
        this.source = source;
        this.at = 0;
        this.runs = 0; // repeats with no end
        this.nested = false; // one thing to repeat inside another
        this.fits = new Map();
        this.marks = 0;
        const steps = this.choices();
        this.steps = steps && steps.length < RV_PATTERN_STEPS ? steps.map((step) => [...step]) : null;
        if (!this.steps) return;
        this.steps.push([RV_P_DONE]);
        // The marks around each step, the last one first.
        let around = [];
        for (const step of this.steps) {
            step.around = around;
            if (step[0] === RV_P_MARK) around = [step[1], ...around];
            else if (step[0] === RV_P_MOVED) around = around.slice(1);
        }
    }

    choices() {
        let steps = [];
        const all = [steps];
        while (this.at < this.source.length && this.source[this.at] !== ")") {
            if (this.source[this.at] === "|") {
                this.at++;
                all.push((steps = []));
                continue;
            }
            const part = this.repeated();
            if (!part || steps.length + part.length > RV_PATTERN_STEPS) return null;
            for (const step of part) steps.push(step);
        }
        if (all.length > 1) this.many = true;
        return all.reduceRight((rest, one) => [[RV_P_SPLIT, 1, one.length + 2], ...one, [RV_P_JUMP, rest.length + 1], ...rest]);
    }

    repeated() {
        const before = this.many;
        this.many = false;
        const body = this.one();
        if (!body) return null;
        const count = /^(?:[*+?]|\{(\d+)(,?)(\d*)\})/.exec(this.source.slice(this.at, this.at + 40));
        if (!count) {
            this.many = this.many || before;
            return body;
        }
        this.at += count[0].length;
        const sign = count[0][0];
        const least = sign === "{" ? Number(count[1]) : sign === "+" ? 1 : 0;
        const most = sign === "?" ? 1 : sign === "{" ? (count[3] ? Number(count[3]) : count[2] ? Infinity : least) : Infinity;
        if (most === Infinity) this.runs++;
        if (most > 1 && this.many) this.nested = true;
        this.many = true;
        if (body.length === 1 && body[0][0] === RV_P_ONE) return [[RV_P_RUN, body[0][1], least, most]];
        const copies = most === Infinity ? least + 1 : most;
        if (copies * (body.length + 3) > RV_PATTERN_STEPS) return null;
        const steps = [];
        for (let i = 0; i < least; i++) steps.push(...body);
        // One more that takes nothing isn't one more.
        const more = (mark) => [[RV_P_MARK, mark], ...body, [RV_P_MOVED, mark]];
        if (most === Infinity) steps.push([RV_P_SPLIT, 1, body.length + 4], ...more(this.marks++), [RV_P_JUMP, -body.length - 3]);
        else for (let left = most - least; left > 0; left--) steps.push([RV_P_SPLIT, 1, left * (body.length + 3)], ...more(this.marks++));
        return steps;
    }

    one() {
        const s = this.source;
        for (const edge of [RV_EDGE, RV_NOT_EDGE])
            if (s.startsWith(edge, this.at)) {
                this.at += edge.length;
                return [[RV_P_HERE, new RegExp(edge, "uy")]];
            }
        const c = s[this.at];
        if (c === "(") {
            this.at += s.startsWith("(?:", this.at) ? 3 : 1;
            const inside = this.choices();
            this.at++;
            return inside;
        }
        if (c === "^" || c === "$") {
            this.at++;
            return [[RV_P_HERE, new RegExp(c === "^" ? "^" : "$", "uy")]];
        }
        let end = this.at + 1;
        if (c === "[") {
            while (s[end] !== "]") end += s[end] === "\\" ? 2 : 1;
            end++;
        } else if (c === "\\") {
            if (/[1-9]/.test(s[end])) return null;
            end += s[end] === "x" ? 3 : s[end] === "u" ? 5 : 1;
        } else end = this.at + (s.codePointAt(this.at) > 0xffff ? 2 : 1);
        const written = s.slice(this.at, end);
        this.at = end;
        if (!this.fits.has(written)) this.fits.set(written, rv_pattern_fits(written));
        return [[RV_P_ONE, this.fits.get(written)]];
    }
}

// Whether a character, by its number, is one of these. Each is asked once.
function rv_pattern_fits(written) {
    const re = new RegExp(`^${written}$`, "u");
    const known = new Map();
    const short = new Int8Array(128);
    const ask = (code) => re.test(String.fromCodePoint(code));
    return (code) => {
        if (code < 128) return (short[code] ||= ask(code) ? 1 : -1) > 0;
        let fits = known.get(code);
        if (fits === undefined) known.set(code, (fits = ask(code)));
        return fits;
    };
}

// Running the steps over one text.
class RvMatcher {
    constructor(steps, text, whole) {
        this.steps = steps;
        this.text = text;
        this.whole = whole;
        this.tried = new Map(); // by step: one bit for each place, in pages
        // A run with no end takes all from `from` up to `to`. What comes after
        // it was tried from every place from `low` on. By step.
        this.stretches = steps.map(() => null);
        this.marks = [];
    }

    // Was this step tried here before? It is now. What comes of it depends on
    // how many of the repeats around it have taken nothing yet.
    seen(step, at) {
        const { around } = this.steps[step];
        let still = 0;
        while (still < around.length && this.marks[around[still]] === at) still++;
        const key = step + still * this.steps.length;
        let pages = this.tried.get(key);
        if (!pages) this.tried.set(key, (pages = []));
        const page = (pages[at >>> 12] ||= new Uint32Array(128));
        const word = (at & 4095) >>> 5;
        const bit = 1 << (at & 31);
        if (page[word] & bit) return true;
        page[word] |= bit;
        return false;
    }

    forget(at) {
        this.stretches.fill(null);
        for (const pages of this.tried.values()) if (pages[at >>> 12]) pages[at >>> 12][(at & 4095) >>> 5] &= ~(1 << (at & 31));
    }

    // Where a match that starts at `at` ends, or -1.
    from(at) {
        const { steps, text } = this;
        const size = text.length;
        const back = []; // step, place, and the least place or -1; or -2, a mark, and what it was
        this.marks.fill(-1);
        let step = 0;
        for (;;) {
            const s = steps[step];
            let fits = true;
            switch (s[0]) {
                case RV_P_ONE: {
                    fits = at < size;
                    if (fits) {
                        const code = text.codePointAt(at);
                        fits = s[1](code);
                        at += code > 0xffff ? 2 : 1;
                    }
                    step++;
                    break;
                }
                case RV_P_RUN: {
                    if (this.seen(step, at)) {
                        fits = false;
                        break;
                    }
                    const from = at;
                    const known = s[3] === Infinity ? this.stretches[step] : null;
                    let count = 0;
                    let least = s[2] === 0 ? at : -1;
                    while (at < size && count < s[3]) {
                        if (known && count >= s[2] && at >= known.from && at <= known.to) {
                            at = known.to;
                            break;
                        }
                        const code = text.codePointAt(at);
                        if (!s[1](code)) break;
                        at += code > 0xffff ? 2 : 1;
                        if (++count === s[2]) least = at;
                    }
                    fits = least >= 0;
                    if (fits && known && known.to === at && at > from) {
                        if (known.from > from) known.from = from;
                        // Taking nothing is for this run to try by itself.
                        fits = s[2] === 0 && known.low <= least;
                        at = fits ? least : known.low;
                    } else if (fits && s[3] === Infinity && at > from) this.stretches[step] = { from, to: at, low: at };
                    step++;
                    if (least >= 0 && at > least) back.push(step, at, least);
                    break;
                }
                case RV_P_SPLIT:
                    if (this.seen(step, at)) {
                        fits = false;
                        break;
                    }
                    back.push(step + s[2], at, -1);
                    step += s[1];
                    break;
                case RV_P_JUMP:
                    step += s[1];
                    break;
                case RV_P_MARK:
                    back.push(-2, this.marks[s[1]], s[1]);
                    this.marks[s[1]] = at;
                    step++;
                    break;
                case RV_P_MOVED:
                    fits = this.marks[s[1]] !== at;
                    step++;
                    break;
                case RV_P_HERE:
                    s[1].lastIndex = at;
                    fits = s[1].test(text);
                    step++;
                    break;
                default:
                    if (!this.whole || at === size) return at;
                    fits = false;
            }
            while (!fits) {
                if (back.length === 0) return -1;
                const least = back.pop();
                at = back.pop();
                step = back.pop();
                if (step === -2) {
                    this.marks[least] = at;
                    continue;
                }
                fits = true;
                if (least < 0) break;
                // The run, one character shorter.
                const run = steps[step - 1];
                let known = run[3] === Infinity ? this.stretches[step - 1] : null;
                if (known && (at > known.to || at < known.from)) known = null;
                if (known && known.low < at) at = known.low;
                if (at <= least) {
                    fits = run[2] === 0;
                    if (!fits) continue;
                    at = least + 1;
                }
                at--;
                if (at > least && rv_in_pair(text, at)) at--;
                if (known && (at > least || run[2] > 0)) known.low = at;
                if (at > least) back.push(step, at, least);
            }
        }
    }
}

// Whether this place is in the middle of one character.
function rv_in_pair(text, at) {
    const [a, b] = [text.charCodeAt(at - 1), text.charCodeAt(at)];
    return a >= 0xd800 && a < 0xdc00 && b >= 0xdc00 && b < 0xe000;
}

// The steps to run over a text this long, or null when JavaScript's own way
// is sure to be quick. At worst that tries every way to share the text out
// between the repeats.
function rv_own_steps(re, source, size, more) {
    re.own ??= new RvSteps(source);
    const own = re.own;
    if (!own.steps) return null;
    if (own.nested && size > 12) return own.steps;
    let ways = 1;
    for (let i = 1; i <= own.runs + more; i++) ways *= size / i;
    return own.runs > 0 && ways > 1e8 ? own.steps : null;
}

function rv_pattern(pattern, whole, method, w) {
    if (typeof pattern !== "string") rv_stop(w, null, `.${method}() needs a pattern as text, but got ${rv_brief(pattern)}.`);
    rv_uncut_text(pattern, "a pattern", w);
    const key = (whole ? "w" : "p") + pattern;
    let re = rv_patterns.get(key);
    if (re) return re;
    let source = "";
    let in_brackets = false;
    for (let i = 0; i < pattern.length; i++) {
        const c = pattern[i];
        if (c === "\\" && i + 1 < pattern.length) {
            // A \ that isn't needed is a mistake to JavaScript.
            const next = pattern[++i];
            // \w is letters and digits of every language, as in C.
            if (next === "w" || (next === "W" && !in_brackets)) {
                source += in_brackets ? `${RV_POSIX_CLASSES.alnum}_` : `[${next === "W" ? "^" : ""}${RV_POSIX_CLASSES.alnum}_]`;
                continue;
            }
            if (next === "W") {
                // Everything from one end of what \w takes to the other, but
                // for it, can't be said inside [ ]: see below.
                source += RV_NOT_WORD;
                continue;
            }
            // The edge of a word, by the same letters as \w.
            if (!in_brackets && (next === "b" || next === "B")) {
                source += next === "b" ? RV_EDGE : RV_NOT_EDGE;
                continue;
            }
            const plain = !/[\p{L}\p{N}^$\\.*+?()[\]{}|\/]/u.test(next) && !(next === "-" && in_brackets);
            source += plain ? next : c + next;
            continue;
        }
        if (c === "[" && !in_brackets) {
            in_brackets = true;
            source += c;
            if (pattern[i + 1] === "^") source += pattern[++i];
            if (pattern[i + 1] === "]") {
                source += "\\]";
                i++;
            }
            continue;
        }
        if (in_brackets && c === "[" && pattern[i + 1] === ":") {
            const end = pattern.indexOf(":]", i + 2);
            const name = end > 0 ? pattern.slice(i + 2, end) : "";
            if (RV_POSIX_CLASSES[name]) {
                source += RV_POSIX_CLASSES[name];
                i = end + 1;
                continue;
            }
        }
        if (in_brackets && c === "[") {
            source += "\\[";
            continue;
        }
        if (c === "]" && in_brackets) in_brackets = false;
        else if (!in_brackets && c === "{") {
            // {,3} is {0,3} to JavaScript.
            const count = pattern.slice(i, pattern.indexOf("}", i) + 1);
            source += count.replace("{,", "{0,");
            i += Math.max(count.length, 1) - 1;
            continue;
        } else if (!in_brackets && (c === "]" || c === "}")) source += "\\"; // an ordinary letter here
        source += c;
    }
    const trouble = rv_pattern_trouble(pattern);
    try {
        if (trouble) throw trouble;
        re = new RegExp(whole ? `^(?:${source})$` : source, whole ? "u" : "gu");
        re.written = source;
    } catch (e) {
        rv_stop(
            w,
            'patterns are like "[0-9]+" (digits), "a|b" (either), ".*" (anything).',
            `${rv_brief(pattern)} isn't a pattern I can read${trouble}.`
        );
    }
    if (rv_patterns.size > 64) rv_patterns.clear();
    rv_patterns.set(key, re);
    return re;
}

function rv_m_matches(target, pattern, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "matches", [pattern], w);
    if (typeof target !== "string") rv_no_method(target, "matches", w);
    const re = rv_pattern(pattern, true, "matches", w);
    const steps = rv_own_steps(re, re.written, target.length, 0);
    return steps ? new RvMatcher(steps, target, true).from(0) >= 0 : re.test(target);
}

function rv_m_find_all(target, pattern, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "find_all", [pattern], w);
    if (typeof target !== "string") rv_no_method(target, "find_all", w);
    const re = rv_pattern(pattern, false, "find_all", w);
    const steps = rv_own_steps(re, re.written, target.length, 1);
    if (!steps) {
        re.lastIndex = 0;
        return new RvList(Array.from(target.matchAll(re), (m) => m[0]));
    }
    const found = [];
    const matcher = new RvMatcher(steps, target, false);
    for (let at = 0; at <= target.length; ) {
        const end = matcher.from(at);
        if (end >= 0) {
            found.push(target.slice(at, end));
            matcher.forget(end);
        }
        if (end > at) at = end;
        else at += at + 1 < target.length && rv_in_pair(target, at + 1) ? 2 : 1;
    }
    return new RvList(found);
}

function rv_m_code(target, w) {
    if (target instanceof RvRecord) return rv_field_call(target, "code", [], w);
    if (typeof target !== "string") rv_no_method(target, "code", w);
    const count = rv_char_count(target);
    if (count !== 1)
        rv_stop(
            w,
            "take one character first, like word[0].code()",
            `.code() needs exactly one character, but got ${rv_brief(target)}, which is ${count} characters.`
        );
    return target.codePointAt(0);
}

// ------------------------------------------------------------ functions

function rv_closure(code, name, param_names, nparams, nrequired) {
    return new RvFunc(code, name, param_names, nparams, nrequired, false);
}

function rv_builtin(code, name, param_names, nparams, nrequired) {
    return new RvFunc(code, name, param_names, nparams, nrequired, true);
}

// Call a function value, checking first that it is one and that it takes
// this many values. `settings` is null for the function's defaults.
function rv_call_with(f, args, settings, w) {
    if (!(f instanceof RvFunc)) rv_stop(w, null, `${rv_brief(f)} is ${rv_type_name(f)}, not a function, so it can't be called.`);
    const argc = args.length;
    if (f.nparams >= 0 && (argc < f.nrequired || argc > f.nparams)) {
        const wanted = f.nrequired === f.nparams ? `${f.nparams}` : `${f.nrequired} to ${f.nparams}`;
        rv_stop(w, null, `${f.name} needs ${wanted} value(s) (${f.param_names}), but got ${argc}.`);
    }
    return f.code(args, settings);
}

const rv_call = (f, args, w) => rv_call_with(f, args, null, w);

// ------------------------------------------------------------ built-ins

function rv_need_list(v, fn, w) {
    if (!(v instanceof RvList)) rv_stop(w, null, `${fn} needs a list, but got ${rv_type_name(v)}.`);
    return v;
}

function rv_need_numbers(list, fn, w) {
    for (const item of list.items)
        if (!rv_is_number(item)) rv_stop(w, null, `${fn} only works on numbers, but the list has ${rv_brief(item)} in it.`);
}

// print: end is 0 new_line, 1 space, 2 nothing; to is 0 output, 1 errors.
function rv_print(args, end, to) {
    const parts = [];
    for (let i = 0; i < args.length; i++) {
        if (i) parts.push(" ");
        const v = args[i];
        if (typeof v === "string") parts.push(v);
        else rv_show_into(parts, v, false);
    }
    if (end === 0) parts.push("\n");
    else if (end === 1) parts.push(" ");
    const text = parts.join("");
    if (to === 0 || rv_testing) rv_out(text);
    else rv_err_write(text);
    if (end !== 0 && !rv_testing && to === 0) rv_flush();
    return null;
}

// --- sorting: every method sorts [key, item] pairs ---

function rv_sort_cmp(a, b, how) {
    const c = rv_order(a[0], b[0]);
    if (c === undefined) {
        if (a[0] instanceof RvRecord || b[0] instanceof RvRecord) {
            const r = a[0] instanceof RvRecord ? a[0] : b[0];
            rv_stop(how.where, "say what to sort by, like <by: fn(p) = p.name>", `I don't know how to put ${r.type.name} values in order.`);
        }
        rv_stop(how.where, null, `I can't sort this list, because ${rv_no_order(a[0], b[0], "it mixes kinds of values (like text and numbers)")}.`);
    }
    return how.high_first ? -c : c;
}

function rv_insertion_sort(items, lo, n, how) {
    for (let i = lo + 1; i < lo + n; i++) {
        const p = items[i];
        let j = i;
        while (j > lo && rv_sort_cmp(p, items[j - 1], how) < 0) {
            items[j] = items[j - 1];
            j--;
        }
        items[j] = p;
    }
}

function rv_merge_sort(items, lo, n, scratch, how) {
    if (n <= 16) {
        rv_insertion_sort(items, lo, n, how);
        return;
    }
    const mid = n >> 1;
    rv_merge_sort(items, lo, mid, scratch, how);
    rv_merge_sort(items, lo + mid, n - mid, scratch, how);
    let i = lo,
        j = lo + mid,
        k = 0;
    const end_i = lo + mid,
        end_j = lo + n;
    while (i < end_i && j < end_j) scratch[k++] = rv_sort_cmp(items[j], items[i], how) < 0 ? items[j++] : items[i++];
    while (i < end_i) scratch[k++] = items[i++];
    while (j < end_j) scratch[k++] = items[j++];
    for (let m = 0; m < n; m++) items[lo + m] = scratch[m];
}

function rv_quick_sort(items, lo, n, how, stable) {
    while (n > 1) {
        const pivot = items[lo + (n >> 1)];
        let left, hi_start, hi;
        if (stable) {
            const less = [],
                same = [],
                more = [];
            for (let i = lo; i < lo + n; i++) {
                const c = rv_sort_cmp(items[i], pivot, how);
                (c < 0 ? less : c === 0 ? same : more).push(items[i]);
            }
            let k = lo;
            for (const p of less) items[k++] = p;
            for (const p of same) items[k++] = p;
            for (const p of more) items[k++] = p;
            left = less.length;
            hi_start = less.length + same.length;
            hi = more.length;
        } else {
            let lt = 0,
                i = 0,
                gt = n - 1;
            while (i <= gt) {
                const c = rv_sort_cmp(items[lo + i], pivot, how);
                if (c < 0) {
                    const t = items[lo + lt];
                    items[lo + lt++] = items[lo + i];
                    items[lo + i++] = t;
                } else if (c > 0) {
                    const t = items[lo + gt];
                    items[lo + gt--] = items[lo + i];
                    items[lo + i] = t;
                } else i++;
            }
            left = lt;
            hi_start = gt + 1;
            hi = n - gt - 1;
        }
        if (left < hi) {
            rv_quick_sort(items, lo, left, how, stable);
            lo += hi_start;
            n = hi;
        } else {
            rv_quick_sort(items, lo + hi_start, hi, how, stable);
            n = left;
        }
    }
}

// sort. method: 0 auto, 1 quick, 2 merge, 3 insertion, 4 radix.
// stable: 0 yes, 1 no. A let list is copied first.
// `sort(xs)` on a line of its own is there to change xs.
function rv_in_place(list, what, copy, w) {
    if (list instanceof RvList && list.locked)
        rv_stop(
            w,
            `make it with var, or keep the copy this gives back:\n    let ${copy} = ${what}(...)`,
            `this list was made with let, so ${what} can't change it in place.`
        );
    return list;
}

function rv_sort(list, high_first, method, stable, by, w) {
    rv_need_list(list, "sort", w);
    if (by !== null && !(by instanceof RvFunc)) rv_stop(w, null, "the by setting needs a function, like <by: fn(x) = x * 2>.");
    if (list.locked) list = new RvList(list.items.slice());
    const items = list.items;
    const n = items.length;
    const pairs = new Array(n);
    for (let i = 0; i < n; i++) {
        const item = items[i];
        pairs[i] = [by instanceof RvFunc ? rv_call(by, [item], w) : item, item];
        if (items.length !== n)
            rv_stop(w, "let the function only look at the item, and change the list before or after.",
                "the <by> function changed how long the list is while it was being sorted.");
    }
    const how = { high_first: high_first !== 0, where: w };
    if (method === 0) method = stable === 1 ? 1 : 2;
    if (method === 1) rv_quick_sort(pairs, 0, n, how, stable === 0);
    else if (method === 3) rv_insertion_sort(pairs, 0, n, how);
    else {
        if (method === 4 && n >= 2) rv_radix_check(pairs, how);
        rv_merge_sort(pairs, 0, n, new Array(n), how);
    }
    rv_may_change(list);
    for (let i = 0; i < n; i++) items[i] = pairs[i][1];
    return list;
}

// Radix sort works on numbers and text; its order is merge sort's.
function rv_radix_check(pairs, how) {
    let numbers = true,
        texts = true;
    for (const [k] of pairs) {
        if (!rv_is_number(k)) numbers = false;
        if (typeof k !== "string") texts = false;
        if (!numbers && !texts) {
            if (rv_order(pairs[0][0], k) === undefined)
                rv_stop(how.where, null, `I can't sort this list, because ${rv_no_order(pairs[0][0], k, "it mixes kinds of values (like text and numbers)")}.`);
            rv_stop(how.where, "use method merge or quick for other values.", `radix sort works on numbers and text, but the list has ${rv_brief(k)} in it.`);
        }
    }
}

function rv_sum_of(list, w) {
    let whole = 0,
        decimal = 0,
        is_decimal = false;
    for (const v of list.items) {
        if (!is_decimal && rv_is_whole(v)) {
            whole = rv_add(whole, v, w);
        } else {
            if (!is_decimal) {
                decimal = rv_as_double(whole);
                is_decimal = true;
            }
            decimal += rv_as_double(v);
        }
    }
    return is_decimal ? rv_dec(decimal) : whole;
}

function rv_sum(list, w) {
    rv_need_list(list, "sum", w);
    rv_need_numbers(list, "sum", w);
    return rv_sum_of(list, w);
}

function rv_average(list, w) {
    rv_need_list(list, "average", w);
    if (list.items.length === 0) rv_stop(w, null, "I can't take the average of an empty list.");
    rv_need_numbers(list, "average", w);
    return rv_dec(rv_as_double(rv_sum_of(list, w)) / list.items.length);
}

function rv_extreme(list, biggest, w) {
    const fn = biggest ? "max" : "min";
    rv_need_list(list, fn, w);
    if (list.items.length === 0) rv_stop(w, null, `an empty list has no ${biggest ? "biggest" : "smallest"} item.`);
    let best = list.items[0];
    for (let i = 1; i < list.items.length; i++) {
        const c = rv_order(list.items[i], best);
        if (c === undefined) rv_stop(w, null, `${fn} can't compare the items in this list, because ${rv_no_order(best, list.items[i], "they are different kinds of values")}.`);
        // With nan in it, a list has no biggest or smallest number.
        if (rv_is_nan(best)) continue;
        if ((biggest ? c > 0 : c < 0) || rv_is_nan(list.items[i])) best = list.items[i];
    }
    return best;
}

const rv_min = (list, w) => rv_extreme(list, false, w);
const rv_max = (list, w) => rv_extreme(list, true, w);

// A number setting like digits or width: whole, and 0 or more.
function rv_places(v, setting, w) {
    if (!rv_is_number(v) || rv_as_double(v) !== Math.floor(rv_as_double(v)) || rv_as_double(v) < 0)
        rv_stop(w, null, `the ${setting} setting needs a whole number that is 0 or more, like <${setting}: 2>.`);
    return rv_as_double(v);
}

function rv_round(x, digits, w) {
    if (!rv_is_number(x)) rv_stop(w, null, `round needs a number, but got ${rv_type_name(x)}.`);
    const places = rv_places(digits, "digits", w);
    if (rv_is_whole(x)) return x;
    const d = rv_as_double(x);
    if (!Number.isFinite(d)) return x;
    // Nothing after the point to round.
    if (Number.isInteger(d)) return places === 0 && d >= -(2 ** 63) && d < 2 ** 63 ? rv_whole(BigInt(d), w) : x;
    const text = rv_fixed(x, places);
    if (places === 0) {
        const whole = BigInt(text);
        if (whole <= RV_MAX && whole >= RV_MIN) return rv_whole(whole, w);
    }
    return rv_dec(Number(text));
}

function rv_filter(list, f, w) {
    rv_need_list(list, "filter", w);
    const out = [];
    for (const item of list.items.slice()) if (rv_truthy(rv_call(f, [item], w))) out.push(item);
    return new RvList(out);
}

function rv_map(list, f, w) {
    rv_need_list(list, "map", w);
    const out = [];
    for (const item of list.items.slice()) out.push(rv_call(f, [item], w));
    return new RvList(out);
}

// take: items of a list or letters of text; from_end is 0 for start, 1 for end
function rv_take(list, count, from_end, w) {
    if (typeof list !== "string") rv_need_list(list, "take", w);
    if (!rv_is_number(count) || rv_as_double(count) < 0) rv_stop(w, null, "take needs a count that is 0 or more.");
    if (Math.floor(rv_as_double(count)) !== rv_as_double(count)) rv_stop(w, null, `take needs a whole number of items, but got ${rv_brief(count)}.`);
    let n = Math.trunc(rv_as_double(count));
    if (typeof list === "string") {
        const letters = Array.from(list);
        if (n >= letters.length) return list;
        return (from_end ? letters.slice(letters.length - n) : letters.slice(0, n)).join("");
    }
    const len = list.items.length;
    if (n > len) n = len;
    return new RvList(from_end ? list.items.slice(len - n) : list.items.slice(0, n));
}

function rv_join(list, with_text, w) {
    rv_need_list(list, "join", w);
    if (typeof with_text !== "string") rv_stop(w, null, 'the with setting needs text in quotes, like <with: ", ">.');
    const parts = [];
    for (let i = 0; i < list.items.length; i++) {
        if (i) parts.push(with_text);
        rv_show_into(parts, list.items[i], false);
    }
    return parts.join("");
}

const rv_to_text = (v) => rv_show(v, false);

// Is a whole number past 64 bits, written out, exactly this decimal? Two
// ids that differ would become the same number if it were only rounded.
const rv_digits_kept = (digits, d) => !Number.isFinite(d) || BigInt(digits.trim()) === BigInt(d);

function rv_to_number(v, w) {
    if (rv_is_number(v)) return v;
    if (typeof v === "string") {
        const s = v.replace(/^[ \t\n\v\f\r]+/, "");
        const digits = s[0] === "-" || s[0] === "+" ? s.slice(1) : s;
        if (/^[0-9]/.test(digits) || /^\.[0-9]/.test(digits)) {
            const whole = /^[-+]?[0-9]+[ \t\n\v\f\r]*$/.exec(s);
            if (whole) {
                const n = BigInt(s.trim());
                if (n <= RV_MAX && n >= RV_MIN) return rv_whole(n, w);
            }
            const m = /^[-+]?(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:[eE][-+]?[0-9]+)?/.exec(s);
            const stop = s.length - s.replace(/^[0-9+\-.eE]*/, "").length;
            if (m && m[0].length === stop && /^[ \t\n\v\f\r]*$/.test(s.slice(stop))) {
                const d = Number(m[0]);
                if (!Number.isFinite(d)) rv_stop(w, null, `${rv_brief(v)} is too big to be a number (the most is about 1.8e308).`);
                if (whole && !rv_digits_kept(s, d))
                    rv_stop(
                        w,
                        "keep it as text, or write it with a point if it may be rounded.",
                        `${rv_brief(v)} has more digits than a number can hold exactly.`
                    );
                return rv_dec(d);
            }
        }
    }
    rv_stop(w, null, `${rv_brief(v)} is not a number.`);
}

// Reading a line someone types. Under node it waits for it; a page can
// give its own way with rv_set_input.
let rv_input_line = null;
function rv_input(argc, prompt) {
    if (argc > 0) rv_out(rv_show(prompt, false));
    rv_flush();
    if (rv_input_line) return rv_input_line();
    if (!rv_fs) return "";
    rv_keys_pause();
    let line = [];
    const one = Buffer.alloc(1);
    let n = 1;
    for (;;) {
        try {
            n = rv_fs.readSync(0, one, 0, 1, null);
        } catch (e) {
            if (e.code === "EAGAIN") continue;
            if (e.code === "EOF") {
                n = 0;
                break;
            }
            throw e;
        }
        if (n === 0 || one[0] === 10) break;
        line.push(one[0]);
    }
    if (n === 0 && line.length === 0) rv_input_has_ended = true;
    if (line.length && line[line.length - 1] === 13) line.pop();
    return Buffer.from(line).toString("utf8");
}

// A value inside { } in text, with its digits, width and align settings.
// 1234567.5 as 1,234,567.5, or with lakhs as 12,34,567.5.
function rv_add_commas(number, lakhs) {
    if (number.includes("e")) return number;
    const [whole, rest] = number.split(".");
    const cut = lakhs ? whole.replace(/\B(?=(\d\d)*\d{3}$)/g, ",") : whole.replace(/\B(?=(\d{3})+$)/g, ",");
    return rest === undefined ? cut : `${cut}.${rest}`;
}

function rv_slot(v, digits, width, align, commas, using, w) {
    // `using text <digits: 2>` is for the numbers after it, and leaves the rest as they are.
    if (using && !rv_is_number(v)) {
        if (using & 1) digits = null;
        if (using & 2) commas = 0;
    }
    if (!commas && digits === null && width === 0) return rv_show(v, false);
    let piece;
    if (digits !== null) {
        const places = rv_places(digits, "digits", w);
        if (!rv_is_number(v)) rv_stop(w, null, `<digits: ...> only works on numbers, but this is ${rv_type_name(v)}.`);
        piece = rv_fixed(v, places);
    } else {
        piece = rv_show(v, false);
    }
    if (commas) {
        if (!rv_is_number(v)) rv_stop(w, null, `<commas: ...> only works on numbers, but this is ${rv_type_name(v)}.`);
        piece = rv_add_commas(piece, commas === 2);
    }
    const wanted = rv_places(width, "width", w);
    const have = rv_char_count(piece);
    const pad = wanted > have ? wanted - have : 0;
    const before = align === 1 ? pad : align === 2 ? Math.floor(pad / 2) : 0;
    return " ".repeat(before) + piece + " ".repeat(pad - before);
}

function rv_character(code, w) {
    const n = rv_is_number(code) && Number.isFinite(rv_as_double(code)) ? rv_whole_or_undefined(code) : undefined;
    if (n === undefined || n < 0 || n > 0x10ffff)
        rv_stop(w, null, `character needs a character's number, 0 to 1114111, but got ${rv_brief(code)}.`);
    code = Number(n);
    if (code >= 0xd800 && code <= 0xdfff)
        rv_stop(w, null, `${rv_brief(code)} isn't a character: 55296 to 57343 are kept for UTF-16's surrogate pairs.`);
    return String.fromCodePoint(Number(code));
}

function rv_kind(v) {
    if (v === null || v === undefined) return "nothing";
    switch (typeof v) {
        case "boolean":
            return "bool";
        case "bigint":
        case "number":
            return "number";
        case "string":
            return "text";
    }
    if (v instanceof RvDec) return "number";
    if (v instanceof RvList) return "list";
    if (v instanceof RvDict) return "dict";
    if (v instanceof RvResult) return "result";
    if (v instanceof RvFunc) return "function";
    if (v instanceof RvTask) return "task";
    if (v instanceof RvRecord) return v.type.name;
    return "pointer";
}

function rv_stop_with(message, w) {
    rv_stop(w, null, rv_show(message, false));
}

// Built-ins used as values, like map(xs, text) or <by: round>.
const rvb_print = (a) => rv_print(a, 0, 0);
const rvb_sort = (a) => rv_sort(a[0], 0, 0, 0, null, RV_NOWHERE);
const rvb_average = (a) => rv_average(a[0], RV_NOWHERE);
const rvb_sum = (a) => rv_sum(a[0], RV_NOWHERE);
const rvb_min = (a) => rv_min(a[0], RV_NOWHERE);
const rvb_max = (a) => rv_max(a[0], RV_NOWHERE);
const rvb_round = (a) => rv_round(a[0], 0, RV_NOWHERE);
const rvb_filter = (a) => rv_filter(a[0], a[1], RV_NOWHERE);
const rvb_map = (a) => rv_map(a[0], a[1], RV_NOWHERE);
const rvb_take = (a) => rv_take(a[0], a[1], 0, RV_NOWHERE);
const rvb_join = (a) => rv_join(a[0], ", ", RV_NOWHERE);
const rvb_text = (a) => rv_to_text(a[0]);
const rvb_kind = (a) => rv_kind(a[0]);
const rvb_character = (a) => rv_character(a[0], RV_NOWHERE);
const rvb_number = (a) => rv_to_number(a[0], RV_NOWHERE);
const rvb_stop = (a) => rv_stop_with(a[0], RV_NOWHERE);
const rvb_input = (a) => rv_input(a.length, a.length ? a[0] : null);
const rvb_ok = (a) => rv_ok(a[0]);
const rvb_err = (a) => rv_err(a[0]);
const rvb_attempt = (a) => rv_attempt(a[0], 0, RV_NOWHERE);
const rvb_spawn = (a) => rv_spawn(a[0], RV_NOWHERE);
const rvb_await = (a) => rv_await(a[0], RV_NOWHERE);
const rvb_await_first = (a) => rv_await_first(a[0], RV_NOWHERE);

// ------------------------------------------------------------ errors as values

const rv_ok = (value) => new RvResult(true, value);
const rv_err = (message) => new RvResult(false, message);
const rv_is_result = (v, ok) => v instanceof RvResult && v.ok === ok;

// `value?` inside a function: an err(...) or nothing goes straight back
// to the caller, by throwing this to the top of the function.
class RvPassUp {
    constructor(value) {
        this.value = value;
    }
}

function rv_try(v) {
    if (rv_passes_up(v)) throw new RvPassUp(v);
    return rv_inside(v);
}

// In a function that makes promises: `checks` asks if nothing keeps them.
function rv_try_kept(v, checks) {
    if (v === null) checks();
    return rv_try(v);
}

function rv_passes_up(v) {
    return v === null || (v instanceof RvResult && !v.ok);
}

// What's inside an ok(...); any other value is itself.
function rv_inside(v) {
    return v instanceof RvResult ? v.value : v;
}

// `value?` outside any function: the program stops with it.
function rv_try_top(v, w) {
    if (v === null) rv_stop(w, null, "this is nothing, so ? stopped the program here.");
    if (rv_is_result(v, false)) rv_stop(w, null, rv_show(v.value, false));
    return v instanceof RvResult ? v.value : v;
}

// A call on a line of its own, whose value nothing looks at: see rove.c.
function rv_heard(v, w) {
    if (!rv_is_result(v, false)) return;
    rv_stop(
        w,
        "look at the result with match, or pass the failure on with ?.\nTo ignore it on purpose, write: let _ = ...",
        "this failed, and nothing looked at the result: " + rv_show(v.value, false)
    );
}

// map(items, save) as a line of its own: a failure of one of them.
function rv_heard_each(v, w) {
    if (v instanceof RvList) for (const one of v.items) rv_heard(one, w);
}

// The file and line of a stop, for attempt(...) <place: shown>, and which
// line called in, when it's inside a library.
function rv_say_place(w) {
    w = rv_your_line(w);
    if (!w[1] || w[0] >= rv_files.length) return "";
    const said = (at) => `${rv_files[at[0]].name}, line ${at[1]}`;
    const from = rv_is_standard(w) ? null : rv_library_calls.findLast((at) => !rv_is_standard(at));
    return from && from[1] ? ` (${said(w)}, called from ${said(from)})` : ` (${said(w)})`;
}

// attempt(f): ok(what f gives back), or err(why) if it stopped.
function rv_attempt(f, show_place, w) {
    if (!(f instanceof RvFunc))
        rv_stop(
            w,
            "put fn() = in front, so attempt is what runs it, like: attempt(fn() = number(t))",
            `attempt needs a function to run, but got ${rv_type_name(f)}.`
        );
    const saved = rv_save_state();
    let got;
    try {
        got = rv_call(f, [], w);
    } catch (e) {
        const stop = rv_as_stop(e);
        if (!stop) throw e;
        const place = show_place ? rv_say_place(stop.w) : "";
        rv_restore_state(saved);
        return rv_err(stop.message + place);
    }
    return got instanceof RvResult ? got : rv_ok(got);
}

// ------------------------------------------------------------ tasks

// JavaScript can't stop in the middle of a function to let another go on,
// so a task runs from start to end where it's started. Its answer, or what
// stopped it, waits for await, as in rove.c.

// The tasks that the functions running now started, and still look after.
const rv_tasks = [];
const rv_task_mark = () => rv_tasks.length;

// spawn fetch(url): `f` makes the call.
function rv_spawn(f, w) {
    if (!(f instanceof RvFunc)) rv_stop(w, "like: spawn fetch(url)", `spawn starts a call, but got ${rv_type_name(f)}.`);
    const t = new RvTask(w);
    const saved = rv_save_state();
    try {
        t.value = rv_call(f, [], w);
    } catch (e) {
        t.stop = rv_as_stop(e);
        if (!t.stop) throw e;
        rv_restore_state(saved);
    }
    if (t.stop || rv_is_result(t.value, false)) rv_tasks.push(t);
    return t;
}

// What a task gave back. If it stopped, so does this.
function rv_task_value(t, w) {
    t.looked = true;
    if (t.stop) throw new RvStop(t.stop.message, t.stop.w[1] > 0 ? t.stop.w : w, t.stop.fix);
    return t.value;
}

function rv_task_of(v, what, w) {
    if (!(v instanceof RvTask))
        rv_stop(w, "start one with spawn, like: let page = spawn fetch(url)", `${what} needs a task, but got ${rv_type_name(v)}.`);
    return v;
}

function rv_await(what, w) {
    if (!(what instanceof RvList)) return rv_task_value(rv_task_of(what, "await", w), w);
    for (const t of what.items) rv_task_of(t, "await", w).looked = true;
    return new RvList(what.items.map((t) => rv_await(t, w)));
}

// The first in the list is the first that was done.
function rv_await_first(tasks, w) {
    if (!(tasks instanceof RvList))
        rv_stop(w, "like: await first([a, b])", `await first needs a list of tasks, but got ${rv_type_name(tasks)}.`);
    if (!tasks.items.length) rv_stop(w, null, "await first needs at least one task, but the list is empty.");
    for (const t of tasks.items) rv_task_of(t, "await first", w);
    for (const t of tasks.items) t.looked = true;
    return rv_task_value(tasks.items[0], w);
}

// `await task` as a line of its own: an err(...) would go unseen.
function rv_await_line(got, w) {
    if (got instanceof RvList) {
        for (const one of got.items) {
            if (!rv_is_result(one, false)) continue;
            rv_stop(
                w,
                "keep the list and look at each: let answers = await ...\nTo ignore them on purpose, write: let _ = await ...",
                `a task gave back err(${rv_brief(one.value)}), and nothing looks at it.`
            );
        }
        return;
    }
    if (!rv_is_result(got, false)) return;
    rv_stop(
        w,
        "look at it with match, or pass it up with: (await task)?",
        `the task gave back err(${rv_brief(got.value)}), and nothing looks at it.`
    );
}

// The end of whatever started tasks: one that failed, and that nothing
// waited for, is told about here.
function rv_tasks_end(mark) {
    if (rv_tasks.length === mark) return;
    const failed = rv_tasks.slice(mark).find((t) => !t.looked);
    rv_tasks.length = mark;
    if (!failed) return;
    if (failed.stop) rv_task_value(failed, failed.from);
    rv_stop(
        failed.from,
        "look at what it gives back, with await.",
        `this task gave back err(${rv_brief(failed.value.value)}), and nothing waited for it.`
    );
}

// ------------------------------------------------------------ math

function rv_num(v, fn, w) {
    if (!rv_is_number(v)) rv_stop(w, null, `math.${fn} needs a number, but got ${rv_type_name(v)}.`);
    return rv_as_double(v);
}

// A result that is a whole number stays one, so math.abs(-3) shows 3.
function rv_number_result(d) {
    if (d === Math.floor(d) && Math.abs(d) < 9e15) return d + 0;
    return rv_dec(d);
}

function rv_math_sqrt(x, w) {
    const d = rv_num(x, "sqrt", w);
    if (d < 0) rv_stop(w, null, `math.sqrt can't take the square root of a negative number (${rv_brief(x)}).`);
    return rv_dec(Math.sqrt(d));
}
function rv_math_abs(x, w) {
    if (rv_is_whole(x)) return x < 0 ? rv_neg(x, w) : x;
    return rv_dec(Math.abs(rv_num(x, "abs", w)));
}
// A decimal with nothing after the point, as the whole number it is if it fits in one, like round's answer.
const rv_whole_if_fits = (d, w) => (d >= -(2 ** 63) && d < 2 ** 63 ? rv_whole(BigInt(d), w) : rv_dec(d));
const rv_math_floor = (x, w) => (rv_is_whole(x) ? x : rv_whole_if_fits(Math.floor(rv_num(x, "floor", w)), w));
const rv_math_ceil = (x, w) => (rv_is_whole(x) ? x : rv_whole_if_fits(Math.ceil(rv_num(x, "ceil", w)), w));
// `math.floor(a / b)` and `math.ceil(a / b)`. A decimal can't hold what two
// huge whole numbers divide to, so for whole numbers these never make one.
// `at` is where the / is.
function rv_math_floor_of(a, b, at, w) {
    if (!rv_is_whole(a) || !rv_is_whole(b) || b === 0) return rv_math_floor(rv_div(a, b, at), w);
    const left = rv_rem(a, b, at);
    return left === 0 ? rv_div(a, b, at) : rv_whole((rv_big(a) - rv_big(left)) / rv_big(b), w);
}
function rv_math_ceil_of(a, b, at, w) {
    if (!rv_is_whole(a) || !rv_is_whole(b) || b === 0) return rv_math_ceil(rv_div(a, b, at), w);
    return rv_rem(a, b, at) === 0 ? rv_div(a, b, at) : rv_whole(rv_big(rv_math_floor_of(a, b, at, w)) + 1n, w);
}
// e^x and x^y, worked out the way Arm's optimized routines do (their exp.c and pow.c:
// Copyright (c) 2018, Arm Limited, MIT licence), which is what glibc and musl
// use too. Having them here gives a program the same last digit on every
// computer, and in JavaScript.
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions: the above copyright
// notice and this permission notice shall be included in all copies or
// substantial portions of the Software. The Software is provided "as is",
// without warranty of any kind.
// For each k below 128, 2^(k/128) is about [2k + 1] * (1 + [2k]).
const rv_exp_table = [
    0.0, 1.0, 9.447885451727066e-17, 1.0054299011128027, -1.507066976926039e-17, 1.0108892860517005,
    -5.679155082825012e-17, 1.016378314910953, 4.9997448722726326e-17, 1.0218971486541166,
    -4.823683599994895e-17, 1.0274459491187637, 7.357846871247418e-18, 1.0330248790212284,
    5.773230223741951e-17, 1.0386341019613787, 8.189317638195515e-17, 1.0442737824274138,
    5.326891139980878e-17, 1.0499440858006872, 1.6665881442326747e-18, 1.0556451783605572,
    -1.128113245461828e-17, 1.061377227289262, -7.402825309426177e-17, 1.0671404006768237,
    -3.578659767309563e-18, 1.0729348675259756, -6.170654745608695e-17, 1.0787607977571199,
    2.919139999949279e-17, 1.0846183622133092, -2.7939114859515733e-17, 1.0905077326652577,
    -5.399285355184285e-17, 1.0964290818163769, 4.776959425256223e-17, 1.102382583307841,
    -7.927701432338473e-17, 1.1083684117236787, 9.341710609905046e-17, 1.1143867425958924,
    -5.534520675707472e-17, 1.1204377524096067, 4.585670326662351e-17, 1.1265216186082418,
    2.8582430411116143e-17, 1.1326385195987192, 7.826573258636076e-17, 1.1387886347566916,
    4.053626906769216e-17, 1.1449721444318042, 2.823784425951061e-17, 1.1511892299529827,
    -7.882802262487991e-17, 1.1574400736337511, 3.2904726646008416e-17, 1.1637248587775775,
    -1.5792094703347882e-18, 1.1700437696832502, 4.721368121170128e-17, 1.1763969916502812,
    1.3045277096919659e-17, 1.182784710984341, 3.3484623336251524e-17, 1.189207115002721,
    3.8611199774925664e-17, 1.1956643920398273, 5.527550048505249e-17, 1.202156731452703,
    -3.927184172445234e-17, 1.2086843236265816, -6.346552106729483e-17, 1.215247359980469,
    -8.684417614865944e-17, 1.2218460329727576, -1.5456342819397733e-17, 1.22848053610687,
    -8.70763476495455e-17, 1.2351510639369334, 3.750854201303127e-17, 1.241857812073484,
    -6.616854503526488e-17, 1.2486009771892048, -5.346099009198751e-18, 1.255380757024691,
    -2.443726321015018e-17, 1.2621973503942507, 2.1023049675215714e-18, 1.2690509571917332,
    7.771067937501065e-17, 1.275941778396392, 1.3357510088834541e-17, 1.2828700160787783,
    6.938291696959204e-17, 1.2898358734066657, 1.9572585293112036e-17, 1.2968395546510096,
    6.632256961675804e-17, 1.3038812651919358, -5.478069123926778e-17, 1.3109612115247644,
    -4.140839310392624e-17, 1.318079601266064, -2.1571477251208752e-17, 1.3252366431597413,
    -3.8287766552120535e-17, 1.3324325470831615, 6.663804589232195e-17, 1.339667524053303,
    2.3936187400285282e-17, 1.3469417862329458, 5.68648095791174e-17, 1.3542555469368927,
    1.1264523354521684e-18, 1.3616090206382248, 7.007875046906994e-17, 1.3690024229745905,
    -5.0119214278381254e-17, 1.3764359707545302, -4.8923067513522756e-17, 1.383909881963832,
    -3.5260089953269434e-17, 1.3914243757719262, -6.872303720902018e-17, 1.3989796725383112,
    5.001446664133532e-18, 1.4065759938190154, -6.835808657661922e-17, 1.4142135623730951,
    -1.1307344092910212e-17, 1.4218926021691656, -8.416011634717156e-18, 1.42961333839197,
    -2.9247977035436566e-17, 1.4373759974489824, -2.092304381843353e-17, 1.4451808069770467,
    -3.9778645875427124e-17, 1.4530279958490526, -3.833464968654295e-17, 1.460917794180647,
    5.763611164480894e-17, 1.4688504333369818, -2.3591094770850053e-17, 1.4768261459394993,
    7.260074661098575e-17, 1.4848451658727524, 9.50689710108796e-18, 1.4929077282912648,
    -4.272956133839906e-17, 1.5010140696264256, -6.735219232374683e-17, 1.5091644275934228,
    -2.8396044410430936e-17, 1.5173590411982147, -7.226635472101257e-17, 1.5255981507445384,
    5.786121003395918e-17, 1.533881997840956, 5.1548301170786783e-17, 1.5422108254079407,
    -9.416257568878152e-18, 1.550584877685, 2.4253985766689806e-17, 1.559004400237837, -6.604314051707707e-17,
    1.567469639965553, -6.432131775424189e-18, 1.5759808451078865, -1.2204007601863921e-17, 1.5845382652524937,
    -6.336161863401293e-17, 1.593142151342267, -3.7800879246373815e-17, 1.6017927556826934,
    1.5341410053603723e-17, 1.6104903319492543, 1.2932855580427452e-17, 1.6192351351948637,
    -4.123367330661149e-17, 1.6280274218573478, 4.703083974463456e-17, 1.6368674497669644,
    -6.152602891550265e-17, 1.645755478153965, 5.827849326195279e-17, 1.6546917676561943,
    3.540948262646183e-17, 1.6636765803267364, -3.2741571320938764e-17, 1.6727101796415966,
    4.875160526227062e-17, 1.681792830507429, -5.718569790077838e-17, 1.6909247992693053,
    -4.719539664590972e-18, 1.7001063537185235, -5.773451958805706e-17, 1.709337763100463,
    -1.0772487078934056e-17, 1.718619298122478, -6.221808618533911e-17, 1.7279512309618377,
    1.821405440362259e-17, 1.7373338352737062, -6.155536546227639e-17, 1.746767386199169,
    1.685487290628973e-17, 1.7562521603732995, 5.3581249177694816e-17, 1.7657884359332727,
    3.621615935336894e-17, 1.7753764925265212, 8.588379527574144e-18, 1.785016611318935, 1.01562190116415e-17,
    1.7947090750031072, -2.869134889187244e-17, 1.804454167806624, -5.495118966122005e-17, 1.8142521755003989,
    -5.56965572431627e-17, 1.8241033854070534, 1.790126907604513e-17, 1.8340080864093424,
    -3.2211766346200164e-17, 1.843966568958626, 5.265370768556274e-17, 1.8539791250833855,
    3.5089866402403033e-17, 1.864046048397789, -3.266924100901318e-17, 1.8741676341103,
    -4.3657593008079375e-17, 1.8843441790323345, 1.7963932659833022e-17, 1.8945759815869656,
    3.4300925275214166e-17, 1.9048633418176741, -5.545065618639427e-17, 1.9152065613971474,
    -5.149009745457733e-17, 1.925605943636125, 5.336805878514151e-17, 1.9360617934922943,
    3.498978661192973e-17, 1.9465744175792332, 4.5784915277060095e-17, 1.9571441241754002,
    -5.241934575393899e-17, 1.9677712232331759, 2.0414278897578303e-17, 1.978456026387951,
    4.124842848606488e-18, 1.9891988469672663,
];

// 1/c, and the log of c in two parts, for 128 c's from 0.7 to 1.4.
const rv_log_table = [
    1.4140625, -0.3464667673462145, 5.929407345889625e-15, 1.40625, -0.34092658697056777,
    -2.544157440035963e-14, 1.3984375, -0.3353555419211034, -3.443525940775045e-14, 1.390625,
    -0.3297532863724655, -2.500123826022799e-15, 1.3828125, -0.32411946865420305, -8.929337133850617e-15,
    1.375, -0.31845373111855224, 1.7625431312172662e-14, 1.3671875, -0.31275571000389846,
    1.5688303180062087e-15, 1.359375, -0.3070250352949415, 2.9655274673691784e-14, 1.3515625,
    -0.3012613305781997, 3.7923164802093147e-14, 1.34375, -0.2954642128938758, 3.993416384387844e-14,
    1.3359375, -0.28963329258306203, 1.9352855826489123e-14, 1.3359375, -0.28963329258306203,
    1.9352855826489123e-14, 1.328125, -0.28376817313062475, -1.9852665484979036e-14, 1.3203125,
    -0.27786845100342816, -2.814323765595281e-14, 1.3125, -0.2719337154836694, 2.7643769993528702e-14,
    1.3046875, -0.2659635484970977, -4.025092402293806e-14, 1.296875, -0.25995752443691345,
    -1.2621729398885316e-14, 1.2890625, -0.25391520998095984, -3.600176732637335e-15, 1.2890625,
    -0.25391520998095984, -3.600176732637335e-15, 1.28125, -0.2478361639045943, 1.3029797173308663e-14,
    1.2734375, -0.2417199368871934, 4.8230289429940886e-14, 1.265625, -0.23556607131274632,
    -2.0592242769647135e-14, 1.2578125, -0.22937410106487732, 3.149265065191484e-14, 1.25,
    -0.22314355131425145, 4.169796584527195e-14, 1.25, -0.22314355131425145, 4.169796584527195e-14, 1.2421875,
    -0.21687393830063684, 2.2477465222466186e-14, 1.234375, -0.21056476910735, 3.6507188831790577e-16,
    1.2265625, -0.2042155414286526, -3.827767260205414e-14, 1.2265625, -0.2042155414286526,
    -3.827767260205414e-14, 1.21875, -0.19782574332987224, -4.7641388950792196e-14, 1.2109375,
    -0.19139485299967873, 4.9278276214647115e-14, 1.203125, -0.18492233849406148, 4.9485167661250996e-14,
    1.203125, -0.18492233849406148, 4.9485167661250996e-14, 1.1953125, -0.1784076574728033,
    -1.5003333854266542e-14, 1.1875, -0.17185025692663203, -2.7194441649495324e-14, 1.1875,
    -0.17185025692663203, -2.7194441649495324e-14, 1.1796875, -0.1652495728952772, -2.99659267292569e-14,
    1.171875, -0.15860503017665906, 2.0472357800461955e-14, 1.171875, -0.15860503017665906,
    2.0472357800461955e-14, 1.1640625, -0.15191604202584585, 3.879296723063646e-15, 1.15625,
    -0.1451820098444614, -3.6506824353335045e-14, 1.1484375, -0.13840232285906495, -5.4183331379008994e-14,
    1.1484375, -0.13840232285906495, -5.4183331379008994e-14, 1.140625, -0.131576357788731,
    1.1729485484531301e-14, 1.140625, -0.131576357788731, 1.1729485484531301e-14, 1.1328125,
    -0.12470347850091912, -3.811763084710266e-14, 1.125, -0.11778303565643, 4.654729747598445e-14, 1.125,
    -0.11778303565643, 4.654729747598445e-14, 1.1171875, -0.11081436634026431, -2.5799991283069902e-14,
    1.109375, -0.10379679368168127, 3.7700471749674615e-14, 1.109375, -0.10379679368168127,
    3.7700471749674615e-14, 1.1015625, -0.09672962645856842, 1.7306161136093256e-14, 1.1015625,
    -0.09672962645856842, 1.7306161136093256e-14, 1.09375, -0.089612158689647, -4.012913552726574e-14,
    1.0859375, -0.08244366921110213, 2.7541708360737882e-14, 1.0859375, -0.08244366921110213,
    2.7541708360737882e-14, 1.078125, -0.07522342123763792, 5.0396178134370583e-14, 1.078125,
    -0.07522342123763792, 5.0396178134370583e-14, 1.0703125, -0.06795066190852594, 1.8195060030168815e-14,
    1.0625, -0.06062462181648698, 5.213620639136504e-14, 1.0625, -0.06062462181648698, 5.213620639136504e-14,
    1.0546875, -0.053244514518837605, 2.532168943117445e-14, 1.0546875, -0.053244514518837605,
    2.532168943117445e-14, 1.046875, -0.045809536031242715, -5.148849572685811e-14, 1.046875,
    -0.045809536031242715, -5.148849572685811e-14, 1.0390625, -0.038318864302141264, 4.6652946995830086e-15,
    1.0390625, -0.038318864302141264, 4.6652946995830086e-15, 1.03125, -0.03077165866670839,
    -4.529814257790929e-14, 1.03125, -0.03077165866670839, -4.529814257790929e-14, 1.0234375,
    -0.023167059281490765, -4.361324067851568e-14, 1.015625, -0.015504186535963527, -1.7274567499706107e-15,
    1.015625, -0.015504186535963527, -1.7274567499706107e-15, 1.0078125, -0.0077821404420319595,
    -2.298941004620351e-14, 1.0078125, -0.0077821404420319595, -2.298941004620351e-14, 1.0, 0.0, 0.0, 1.0, 0.0,
    0.0, 0.9921875, 0.007843177461040796, -1.4902732911301337e-14, 0.984375, 0.01574835696817445,
    -3.527980389655325e-14, 0.9765625, 0.023716526617363343, -4.730054772033249e-14, 0.96875,
    0.03174869831457272, 7.580310369375161e-15, 0.9609375, 0.039845908547249564, -4.9893776716773285e-14,
    0.953125, 0.048009219186383234, -2.262629393030674e-14, 0.9453125, 0.056239718322899535,
    -2.345674491018699e-14, 0.94140625, 0.06038051098892083, -1.3352588834854848e-14, 0.93359375,
    0.06871389254808946, -3.765296820388875e-14, 0.92578125, 0.07711730334438016, 5.1128335719851986e-14,
    0.91796875, 0.08559193033545398, -5.046674438470119e-14, 0.9140625, 0.08985632912185793,
    3.1218748807418837e-15, 0.90625, 0.09844007281321865, 3.3871241029241416e-14, 0.8984375,
    0.10709813555638448, -1.7376727386423858e-14, 0.89453125, 0.11145544092528326, 3.957125899799804e-14,
    0.88671875, 0.12022742699821265, -5.2849453521890294e-14, 0.8828125, 0.12464244520731427,
    -3.767012502308738e-14, 0.875, 0.13353139262449076, 3.1859736349078334e-14, 0.87109375,
    0.13800567301939282, 5.0900642926060466e-14, 0.86328125, 0.14701474296180095, 8.710783796122478e-15,
    0.859375, 0.15154989812720032, 6.157896229122976e-16, 0.8515625, 0.16068238169043525,
    3.821577743916796e-14, 0.84765625, 0.16528009093906348, 3.9440046718453496e-14, 0.83984375,
    0.17453941635187675, 2.2924522154618074e-14, 0.8359375, 0.17920142945774842, -3.742530094732263e-14,
    0.83203125, 0.18388527877016259, -2.5223102140407338e-14, 0.82421875, 0.1933193110035063,
    -1.0320443688698849e-14, 0.8203125, 0.19806991376208316, 1.0634128304268335e-14, 0.8125,
    0.20763936477828793, -4.3425422595242564e-14, 0.80859375, 0.21245865121420593, -1.2527395755711364e-14,
    0.8046875, 0.21730127569003344, -5.204008743405884e-14, 0.80078125, 0.22216746534115828,
    -3.979844515951702e-15, 0.79296875, 0.2319714654378231, -4.7955860343296286e-14, 0.7890625,
    0.2369097470783572, 5.015686013791602e-16, 0.78515625, 0.24187253642048745, -7.252318953240293e-16,
    0.78125, 0.2468600779315011, 2.4688324156011588e-14, 0.7734375, 0.2569104137850218, 5.465121253624792e-15,
    0.76953125, 0.26197371574153294, 4.102651071698446e-14, 0.765625, 0.2670627852490952,
    -4.996736502345936e-14, 0.76171875, 0.27217788591576664, 4.903580708156347e-14, 0.7578125,
    0.27731928541618345, 5.089628039500759e-14, 0.75390625, 0.28248725557466514, 1.1782016386565151e-14,
    0.74609375, 0.29290401643288533, 4.727452940514406e-14, 0.7421875, 0.29815337231912054,
    -4.4204083338755686e-14, 0.73828125, 0.3034304294199046, 1.548345993498083e-14, 0.734375,
    0.30873548164959175, 2.1522127491642888e-14, 0.73046875, 0.3140688276249648, 1.1054030169005386e-14,
    0.7265625, 0.31943077076641657, -5.534326352070679e-14, 0.72265625, 0.3248216194012912,
    -5.351646604259541e-14, 0.71875, 0.33024168687052224, 5.4612144489920215e-14, 0.71484375,
    0.3356912916381134, 2.8136969901227338e-14, 0.7109375, 0.3411707574027787, -1.156568624616423e-14,
];

// The bits of one decimal: [0] the low half, [1] the high half.
const rv_one_double = new Float64Array(1);
const rv_halves = new Int32Array(rv_one_double.buffer);

const rv_two_to = (n) => {
    rv_halves[0] = 0;
    rv_halves[1] = (n + 1023) << 20;
    return rv_one_double[0];
};

// sign * e^(x + more), where more is far smaller than x.
function rv_exp_of(x, more, sign) {
    const size = Math.abs(x);
    if (size < 5.551115123125783e-17) return sign;
    if (size >= 1024) return sign * (x > 0 ? Infinity : 0);
    const whole = 184.6649652337873 * x + 6755399441055744.0 - 6755399441055744.0;
    const r = x + whole * -0.005415212348111709 + whole * -1.2864023111638346e-14 + more;
    const near = (whole & 127) * 2;
    const twos = whole >> 7;
    const r2 = r * r;
    const rest =
        rv_exp_table[near] +
        r +
        r2 * (0.49999999999996786 + r * 0.16666666666665886) +
        r2 * r2 * (0.0416666808410674 + r * 0.008333335853059549);
    const two = rv_exp_table[near + 1];
    if (size < 512) {
        const scale = two * rv_two_to(twos);
        return sign * (scale + scale * rest);
    }
    if (whole >= 0) {
        const scale = two * rv_two_to(twos - 1009);
        return sign * (2 ** 1009 * (scale + scale * rest));
    }
    // The smallest numbers have fewer digits, so it's rounded for those.
    const scale = two * rv_two_to(twos + 1022);
    let y = scale + scale * rest;
    if (y < 1) {
        let low = scale - y + scale * rest;
        const high = 1 + y;
        low = 1 - high + y + low;
        y = high + low - 1;
    }
    return sign * (2 ** -1022 * y);
}

const rv_exp = (x) => (Number.isFinite(x) ? rv_exp_of(x, 0, 1) : Math.exp(x));

// The second half of what some of these give back.
let rv_low = 0;
let rv_turns = 0;

// d with the last 27 of its bits dropped, so a product of two is exact.
function rv_top_half(d) {
    rv_one_double[0] = d;
    rv_halves[0] &= ~0x7ffffff;
    return rv_one_double[0];
}

// log(size), in full as the number given back and rv_low.
function rv_log_parts(size) {
    let twos = 0;
    if (size < 2 ** -1022) {
        size *= 2 ** 52;
        twos = -52;
    }
    rv_one_double[0] = size;
    const from = (rv_halves[1] - 0x3fe69555) | 0;
    const near = ((from >>> 13) & 127) * 3;
    twos += from >> 20;
    rv_halves[1] -= from & 0xfff00000;
    const z = rv_one_double[0];
    if (rv_halves[0] < 0) rv_halves[1]++;
    rv_halves[0] = 0;
    const zh = rv_one_double[0];
    const inverse = rv_log_table[near];
    const rh = zh * inverse - 1;
    const rl = (z - zh) * inverse;
    const r = rh + rl;
    const t1 = twos * 0.6931471805598903 + rv_log_table[near + 1];
    const t2 = t1 + r;
    const l1 = twos * 5.497923018708371e-14 + rv_log_table[near + 2];
    const l2 = t1 - t2 + r;
    const a = -0.5 * r;
    const a2 = r * a;
    const a3 = r * a2;
    const ah = -0.5 * rh;
    const ah2 = rh * ah;
    const h = t2 + ah2;
    const l3 = rl * (a + ah);
    const l4 = t2 - h + ah2;
    const p =
        a3 *
        (-0.6666666666666679 +
            r * 0.5000000000000007 +
            a2 * (0.7999999995323976 + r * -0.6666666663487739 + a2 * (-1.142909628459501 + r * 1.0000415263675542)));
    const l = l1 + l2 + l3 + l4 + p;
    const high = h + l;
    rv_low = h - high + l;
    return high;
}

const rv_log = (x) => (Number.isFinite(x) && x > 0 ? rv_log_parts(x) : Math.log(x));

// log(x) * (high + low), for the bases 10 and 2.
function rv_log_times(x, high, low) {
    if (!Number.isFinite(x)) return x;
    const whole = rv_log_parts(x);
    const rest = rv_low;
    const top = rv_top_half(whole);
    return top * high + ((whole - top + rest) * high + whole * low);
}

function rv_power(x, y) {
    let size = Math.abs(x);
    let sign = 1;
    if (!Number.isFinite(x) || !Number.isFinite(y) || x === 0 || y === 0) return Math.pow(x, y);
    if (x < 0) {
        if (Math.floor(y) !== y) return Math.pow(x, y);
        if (y % 2 !== 0) sign = -1;
    }
    if (Math.abs(y) < 2 ** -65 || size === 1) return sign;
    if (Math.abs(y) >= 2 ** 63) return size > 1 === y > 0 ? Infinity : 0;
    const high = rv_log_parts(size);
    const low = rv_low;
    // times y
    rv_one_double[0] = y;
    rv_halves[0] &= ~0x7ffffff;
    const yh = rv_one_double[0];
    rv_one_double[0] = high;
    rv_halves[0] &= ~0x7ffffff;
    const hh = rv_one_double[0];
    return rv_exp_of(yh * hh, (y - yh) * hh + y * (high - hh + low), sign);
}

// sin, cos, tan and atan2, worked out the way fdlibm does:
//
// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
// Developed at SunSoft, a Sun Microsystems, Inc. business.
// Permission to use, copy, modify, and distribute this software is freely
// granted, provided that this notice is preserved.
// The digits of 2/pi, 24 bits at a time, and pi/2 in pieces.
const rv_two_over_pi = [
    0xA2F983, 0x6E4E44, 0x1529FC, 0x2757D1, 0xF534DD, 0xC0DB62, 0x95993C, 0x439041,
    0xFE5163, 0xABDEBB, 0xC561B7, 0x246E3A, 0x424DD2, 0xE00649, 0x2EEA09, 0xD1921C,
    0xFE1DEB, 0x1CB129, 0xA73EE8, 0x8235F5, 0x2EBB44, 0x84E99C, 0x7026B4, 0x5F7E41,
    0x3991D6, 0x398353, 0x39F49C, 0x845F8B, 0xBDF928, 0x3B1FF8, 0x97FFDE, 0x05980F,
    0xEF2F11, 0x8B5A0A, 0x6D1F6D, 0x367ECF, 0x27CB09, 0xB74F46, 0x3F669E, 0x5FEA2D,
    0x7527BA, 0xC7EBE5, 0xF17B3D, 0x0739F7, 0x8A5292, 0xEA6BFB, 0x5FB11F, 0x8D5D08,
    0x560330, 0x46FC7B, 0x6BABF0, 0xCFBC20, 0x9AF436, 0x1DA9E3, 0x91615E, 0xE61B08,
    0x659985, 0x5F14A0, 0x68408D, 0xFFD880, 0x4D7327, 0x310606, 0x1556CA, 0x73A8C9,
    0x60E27B, 0xC08C6B,
];
const rv_half_pi = [1.570796251296997, 7.549789415861596e-8, 5.390302529957765e-15, 3.282003415807913e-22, 1.270655753080676e-29];

// The same for a big x, where the digits of 2/pi that matter are far along.
function rv_less_many_turns(x) {
    let size = Math.abs(x);
    const at = [], f = [], q = [], sum = [], whole = [];
    let e = 0;
    while (size >= 16777216) {
        size *= 5.960464477539063e-8;
        e += 24;
    }
    while (size < 8388608) {
        size *= 2;
        e--;
    }
    for (let i = 0; i < 3; i++) {
        at[i] = Math.floor(size);
        size = (size - at[i]) * 16777216;
    }
    let last = at[2] !== 0 ? 2 : at[1] !== 0 ? 1 : 0;
    let from = e < 3 ? 0 : Math.trunc((e - 3) / 24), shift = e - 24 * (from + 1), terms = 4, half = 0, n = 0;
    let z;
    for (let i = 0; i <= last + 4; i++) f[i] = from - last + i < 0 ? 0 : rv_two_over_pi[from - last + i];
    for (let i = 0; i <= 4; i++) {
        q[i] = 0;
        for (let j = 0; j <= last; j++) q[i] += at[j] * f[last + i - j];
    }
    while (true) {
        z = q[terms];
        for (let i = 0, j = terms; j > 0; i++, j--) {
            let up = Math.floor(5.960464477539063e-8 * z);
            whole[i] = Math.trunc(z - 16777216 * up);
            z = q[j - 1] + up;
        }
        z *= rv_two_to(shift);
        z -= 8 * Math.floor(z * 0.125);
        n = Math.trunc(z);
        z -= n;
        half = 0;
        if (shift > 0) {
            let more = whole[terms - 1] >> (24 - shift);
            n += more;
            whole[terms - 1] -= more << (24 - shift);
            half = whole[terms - 1] >> (23 - shift);
        } else if (shift === 0) {
            half = whole[terms - 1] >> 23;
        } else if (z >= 0.5) {
            half = 2;
        }
        if (half > 0) {
            let carry = false;
            n++;
            for (let i = 0; i < terms; i++) {
                if (carry) {
                    whole[i] = 0xffffff - whole[i];
                } else if (whole[i] !== 0) {
                    carry = true;
                    whole[i] = 0x1000000 - whole[i];
                }
            }
            if (shift === 1) whole[terms - 1] &= 0x7fffff;
            if (shift === 2) whole[terms - 1] &= 0x3fffff;
            if (half === 2) {
                z = 1 - z;
                if (carry) z -= rv_two_to(shift);
            }
        }
        let seen = 0;
        for (let i = terms - 1; i >= 4; i--) seen |= whole[i];
        if (z !== 0 || seen !== 0) break;
        // Too much cancelled: take more digits of 2/pi.
        let more = 1;
        while (whole[4 - more] === 0) more++;
        for (let i = terms + 1; i <= terms + more; i++) {
            f[last + i] = rv_two_over_pi[from + i];
            q[i] = 0;
            for (let j = 0; j <= last; j++) q[i] += at[j] * f[last + i - j];
        }
        terms += more;
    }
    if (z === 0) {
        terms--;
        shift -= 24;
        while (whole[terms] === 0) {
            terms--;
            shift -= 24;
        }
    } else {
        z *= rv_two_to(-shift);
        if (z >= 16777216) {
            let up = Math.floor(5.960464477539063e-8 * z);
            whole[terms] = Math.trunc(z - 16777216 * up);
            terms++;
            shift += 24;
            whole[terms] = Math.trunc(up);
        } else {
            whole[terms] = Math.trunc(z);
        }
    }
    let unit = rv_two_to(shift);
    for (let i = terms; i >= 0; i--) {
        q[i] = unit * whole[i];
        unit *= 5.960464477539063e-8;
    }
    for (let i = terms; i >= 0; i--) {
        sum[terms - i] = 0;
        for (let k = 0; k <= 4 && k <= terms - i; k++) sum[terms - i] += rv_half_pi[k] * q[i + k];
    }
    let y = 0;
    for (let i = terms; i >= 0; i--) y += sum[i];
    let rest = sum[0] - y;
    for (let i = 1; i <= terms; i++) rest += sum[i];
    let minus = (half !== 0) !== (x < 0);
    rv_low = minus ? -rest : rest;
    rv_turns = (x < 0 ? -n : n) & 7;
    return minus ? -y : y;
}

// x less the nearest multiple of pi/2, as the number given back and rv_low.
// rv_turns is which multiple it was.
function rv_less_turns(x) {
    let size = Math.abs(x);
    if (!Number.isFinite(x)) { // infinity is at no angle
        rv_low = rv_turns = 0;
        return NaN;
    }
    if (size < 1647099) {
        let n = x * 0.6366197723675814 + 6755399441055744 - 6755399441055744;
        let r = x - n * 1.5707963267341256, w = n * 6.077100506506192e-11;
        let y = r - w;
        if (Math.abs(y) < size * 3.0517578125e-5) {
            let t = r;
            w = n * 6.077100506303966e-11;
            r = t - w;
            w = n * 2.0222662487959506e-21 - ((t - r) - w);
            y = r - w;
            if (Math.abs(y) < size * 2 ** -48) {
                t = r;
                w = n * 2.0222662487111665e-21;
                r = t - w;
                w = n * 8.4784276603689e-32 - ((t - r) - w);
                y = r - w;
            }
        }
        rv_low = (r - y) - w;
        rv_turns = Math.trunc(n);
        return y;
    }
    return rv_less_many_turns(x);
}

function rv_sin_part(x, low) {
    let z = x * x, w = z * z;
    let r = 0.00833333333332249 + z * (-0.0001984126982985795 + z * 2.7557313707070068e-6) +
               z * w * (-2.5050760253406863e-8 + z * 1.58969099521155e-10);
    let v = z * x;
    return x - ((z * (0.5 * low - v * r) - low) - v * -0.16666666666666632);
}

function rv_cos_part(x, low) {
    let z = x * x, w = z * z;
    let r = z * (0.0416666666666666 + z * (-0.001388888888887411 + z * 2.480158728947673e-5)) +
               w * w * (-2.7557314351390663e-7 + z * (2.087572321298175e-9 + z * -1.1359647557788195e-11));
    let half = 0.5 * z, one = 1 - half;
    return one + (((1 - one) - half) + (z * r - x * low));
}

function rv_sin(x) {
    let low = 0;
    let turns = 0;
    if (Math.abs(x) < 2 ** -26) return x;
    if (Math.abs(x) > 0.785398) {
        x = rv_less_turns(x);
        low = rv_low;
        turns = rv_turns;
    }
    let y = turns & 1 ? rv_cos_part(x, low) : rv_sin_part(x, low);
    return turns & 2 ? -y : y;
}

function rv_cos(x) {
    let low = 0;
    let turns = 0;
    if (Math.abs(x) > 0.785398) {
        x = rv_less_turns(x);
        low = rv_low;
        turns = rv_turns;
    }
    let y = turns & 1 ? rv_sin_part(x, low) : rv_cos_part(x, low);
    return ((turns + 1) & 2) ? -y : y;
}

function rv_tan(x) {
    let low = 0;
    let turns = 0;
    if (Math.abs(x) < 2 ** -27) return x;
    if (Math.abs(x) > 0.785398) {
        x = rv_less_turns(x);
        low = rv_low;
        turns = rv_turns;
    }
    let odd = turns & 1, big = Math.abs(x) >= 0.6744, minus = x < 0;
    if (big) {
        if (minus) {
            x = -x;
            low = -low;
        }
        x = (0.7853981633974483 - x) + (3.061616997868383e-17 - low);
        low = 0;
    }
    let z = x * x, w = z * z;
    let r = 0.13333333333320124 + w * (0.021869488294859542 + w * (0.0035920791075913124 +
               w * (0.0005880412408202641 + w * (7.817944429395571e-5 + w * -1.8558637485527546e-5))));
    let v = z * (0.05396825397622605 + w * (0.0088632398235993 + w * (0.0014562094543252903 +
               w * (0.0002464631348184699 + w * (7.140724913826082e-5 + w * 2.590730518636337e-5)))));
    let s = z * x;
    r = low + z * (s * (r + v) + low) + s * 0.3333333333333341;
    w = x + r;
    if (big) {
        s = odd ? -1 : 1;
        v = s - 2 * (x + (r - w * w / (w + s)));
        return minus ? -v : v;
    }
    if (!odd) return w;
    let wh = rv_top_half(w), a = -1 / w, ah = rv_top_half(a);
    v = r - (wh - x);
    return ah + a * (1 + ah * wh + ah * v);
}

// The angle whose tangent is x, for x from 0 up.
function rv_atan(x) {
    let high = 0, low = 0;
    if (x >= 2 ** 66) return 1.5707963267948966;
    if (x < 2 ** -27) return x;
    if (x >= 2.4375) {
        high = 1.5707963267948966, low = 6.123233995736766e-17;
        x = -1 / x;
    } else if (x >= 1.1875) {
        high = 0.982793723247329, low = 1.3903311031230998e-17;
        x = (x - 1.5) / (1 + 1.5 * x);
    } else if (x >= 0.6875) {
        high = 0.7853981633974483, low = 3.061616997868383e-17;
        x = (x - 1) / (x + 1);
    } else if (x >= 0.4375) {
        high = 0.4636476090008061, low = 2.2698777452961687e-17;
        x = (2 * x - 1) / (2 + x);
    }
    let z = x * x, w = z * z;
    let s1 = z * (0.3333333333333293 + w * (0.14285714272503466 + w * (0.09090887133436507 +
                w * (0.06661073137387531 + w * (0.049768779946159324 + w * 0.016285820115365782)))));
    let s2 = w * (-0.19999999999876483 + w * (-0.11111110405462356 + w * (-0.0769187620504483 +
                w * (-0.058335701337905735 + w * -0.036531572744216916))));
    if (high === 0) return x - x * (s1 + s2);
    return high - ((x * (s1 + s2) - low) - x);
}

function rv_atan2(y, x) {
    if (!Number.isFinite(x) || !Number.isFinite(y) || x === 0 || y === 0) return Math.atan2(y, x);
    let z = rv_atan(Math.abs(y / x));
    if (x < 0) z = 3.141592653589793 - (z - 1.2246467991473532e-16);
    return y < 0 ? -z : z;
}

// How long the line from 0, 0 to x, y is.
function rv_hypot(x, y) {
    if (Math.abs(x) === Infinity || Math.abs(y) === Infinity) return Infinity; // whatever the other is
    let a = Math.abs(x), b = Math.abs(y), scale = 1;
    if (a < b) {
        a = Math.abs(y);
        b = Math.abs(x);
    }
    if (!Number.isFinite(a) || b === 0) return a;
    if (b < a * 2 ** -60) return a + b;
    if (a > 2 ** 510) {
        scale = 2 ** 700;
        a *= 2 ** -700;
        b *= 2 ** -700;
    } else if (b < 2 ** -450) {
        scale = 2 ** -700;
        a *= 2 ** 700;
        b *= 2 ** 700;
    }
    let ah = rv_top_half(a), al = a - ah, bh = rv_top_half(b), bl = b - bh;
    let a2 = a * a, a3 = ah * ah - a2 + 2 * ah * al + al * al;
    let b2 = b * b, b3 = bh * bh - b2 + 2 * bh * bl + bl * bl;
    return scale * Math.sqrt(b3 + a3 + b2 + a2);
}

const rv_math_sin = (x, w) => rv_dec(rv_sin(rv_num(x, "sin", w)));
const rv_math_cos = (x, w) => rv_dec(rv_cos(rv_num(x, "cos", w)));
const rv_math_tan = (x, w) => rv_dec(rv_tan(rv_num(x, "tan", w)));
const rv_math_atan2 = (y, x, w) => rv_dec(rv_atan2(rv_num(y, "atan2", w), rv_num(x, "atan2", w)));
const rv_math_hypot = (x, y, w) => rv_dec(rv_hypot(rv_num(x, "hypot", w), rv_num(y, "hypot", w)));
const rv_math_radians = (x, w) => rv_dec(rv_num(x, "radians", w) * (Math.PI / 180.0));
const rv_math_degrees = (x, w) => rv_dec(rv_num(x, "degrees", w) * (180.0 / Math.PI));
function rv_math_result(d, fn, w) {
    if (Math.abs(d) === Infinity) rv_stop(w, null, `the answer of math.${fn} is too big for a number (the most is about 1.8e308).`);
    return rv_dec(d);
}
function rv_math_pow(x, n, w) {
    const a = rv_num(x, "pow", w),
        b = rv_num(n, "pow", w);
    if (rv_is_whole(x) && rv_is_whole(n) && n >= 0) {
        // Whole numbers give a whole number, exactly.
        let out = 1,
            by = x;
        for (let left = rv_big(n); left; left >>= 1n) {
            if (left & 1n) out = rv_mul(out, by, w);
            if (left > 1n) by = rv_mul(by, by, w);
        }
        return out;
    }
    if (a === 0 && b < 0) rv_stop(w, null, "math.pow can't raise 0 to a number below 0: that divides by zero.");
    if (a < 0 && b !== Math.floor(b))
        rv_stop(w, null, `math.pow can't raise a negative number (${rv_brief(x)}) to a power that isn't whole (${rv_brief(n)}).`);
    return rv_math_result(rv_power(a, b), "pow", w);
}
const rv_math_exp = (x, w) => rv_math_result(rv_exp(rv_num(x, "exp", w)), "exp", w);
function rv_math_log(x, base, w) {
    const d = rv_num(x, "log", w),
        by = base === null ? 0 : rv_num(base, "log", w);
    if (d <= 0) rv_stop(w, null, `math.log needs a number above 0, but got ${rv_brief(x)}.`);
    if (base === null) return rv_dec(rv_log(d));
    if (by <= 0 || by === 1) rv_stop(w, null, `the base setting needs a number above 0 that isn't 1, but got ${rv_brief(base)}.`);
    return rv_dec(by === 10 ? rv_log_times(d, 0.4342944771051407, 4.798111141615973e-9) : by === 2 ? rv_log_times(d, 1.4426950216293335, 1.9259629911266175e-8) : rv_log(d) / rv_log(by));
}
function rv_math_clamp(x, low, high, w) {
    const l = rv_num(low, "clamp", w),
        h = rv_num(high, "clamp", w);
    rv_num(x, "clamp", w);
    if (l > h) rv_stop(w, null, `math.clamp needs low to be no bigger than high, but got ${rv_brief(low)} and ${rv_brief(high)}.`);
    if (rv_as_double(x) < l) return low;
    if (rv_as_double(x) > h) return high;
    return x;
}

// ------------------------------------------------------------ files
//
// Files are there when the program runs under node. A web page has none.

function rv_need_files(fn, w) {
    if (!rv_fs) rv_stop(w, null, `files.${fn} doesn't work in a web browser, which has no files.`);
}

function rv_path(path, fn, w) {
    if (typeof path !== "string") rv_stop(w, null, `files.${fn} needs a path as text, but got ${rv_type_name(path)}.`);
    rv_need_files(fn, w);
    return rv_uncut_text(path, "a path", w);
}

function rv_file_why(e) {
    switch (e.code) {
        case "ENOENT":
            return "there's no file or folder with that name";
        case "EACCES":
            return "this program isn't allowed to use it";
        case "EISDIR":
            return "it's a folder, not a file";
        case "ENOSPC":
            return "the disk is full";
        case "ENOTDIR":
            return "part of the path is a file, not a folder";
    }
    return String(e.message).replace(/^[A-Z]+: /, "").replace(/, .*$/, "");
}

function rv_files_read(path, w) {
    const p = rv_path(path, "read", w);
    try {
        return rv_fs.readFileSync(p, "utf8");
    } catch (e) {
        rv_stop(w, e.code === "ENOENT" ? "check the name, or ask first with files.exists(path)." : null, `I couldn't read "${p}": ${rv_file_why(e)}.`);
    }
}

const rv_files_lines = (path, w) => rv_lines_of(rv_files_read(path, w));

// See rv_only_for_real in rove.c.
function rv_only_for_real(what, w) {
    if (!rv_testing || rv_in_test) return;
    rv_stop(w, "put it under  if not system.is_testing():  or in a file of its own that uses this one.",
        `${what} is outside the tests here, so rove test would have done it for real.`);
}

function rv_file_put(path, text, fn, append, w) {
    rv_only_for_real(`files.${fn}`, w);
    const p = rv_path(path, fn, w);
    if (typeof text !== "string")
        rv_stop(w, "turn it into text first, like text(x).", `files.${fn} needs text to write, but got ${rv_type_name(text)}.`);
    try {
        if (append) rv_fs.appendFileSync(p, text);
        else rv_fs.writeFileSync(p, text);
    } catch (e) {
        rv_stop(w, null, `I couldn't write to "${p}": ${rv_file_why(e)}.`);
    }
    return null;
}

const rv_files_write = (path, text, w) => rv_file_put(path, text, "write", false, w);
const rv_files_append = (path, text, w) => rv_file_put(path, text, "append", true, w);

function rv_stat_of(p) {
    try {
        return rv_fs.statSync(p);
    } catch (e) {
        return null;
    }
}

const rv_files_exists = (path, w) => rv_stat_of(rv_path(path, "exists", w)) !== null;

function rv_files_delete(path, w) {
    rv_only_for_real("files.delete", w);
    const p = rv_path(path, "delete", w);
    try {
        const info = rv_fs.lstatSync(p);
        if (info.isDirectory()) rv_fs.rmdirSync(p);
        else rv_fs.unlinkSync(p);
    } catch (e) {
        rv_stop(w, null, `I couldn't delete "${p}": ${rv_file_why(e)}.`);
    }
    return null;
}

function rv_files_is_folder(path, w) {
    const info = rv_stat_of(rv_path(path, "is_folder", w));
    return info !== null && info.isDirectory();
}

// `outer` has the folders on the way down. A link that leads back to one
// of them isn't followed: that would never end.
function rv_files_list_into(out, p, prefix, deep, w, outer = []) {
    const own = rv_stat_of(p);
    const inside = own ? [...outer, `${own.dev} ${own.ino}`] : outer;
    let names;
    try {
        names = rv_fs.readdirSync(p);
    } catch (e) {
        const why = e.code === "ENOTDIR" ? "it's a file, not a folder" : rv_file_why(e);
        rv_stop(w, null, `I couldn't look in the folder "${p}": ${why}.`);
    }
    for (const name of names) {
        const full = `${p}/${name}`;
        const info = deep ? rv_stat_of(full) : null;
        if (info && info.isDirectory() && !inside.includes(`${info.dev} ${info.ino}`))
            rv_files_list_into(out, full, `${prefix}${name}/`, deep, w, inside);
        else out.push(prefix + name);
    }
}

function rv_files_list(path, deep, w) {
    const p = rv_path(path, "list", w);
    const out = [];
    rv_files_list_into(out, p, "", deep, w);
    out.sort(rv_text_order);
    return new RvList(out);
}

function rv_files_make_folder(path, w) {
    const p = rv_path(path, "make_folder", w);
    for (let i = 1; i <= p.length; i++) {
        if (i < p.length && p[i] !== "/") continue;
        const partial = p.slice(0, i);
        try {
            rv_fs.mkdirSync(partial);
        } catch (e) {
            if (e.code !== "EEXIST") rv_stop(w, null, `I couldn't make the folder "${partial}": ${rv_file_why(e)}.`);
        }
    }
    const info = rv_stat_of(p);
    if (!info || !info.isDirectory()) rv_stop(w, null, `I couldn't make the folder "${p}": a file already has that name.`);
    return null;
}

function rv_copy_tree(from, to, w) {
    let info;
    try {
        info = rv_fs.lstatSync(from);
    } catch (e) {
        rv_stop(w, null, `I couldn't copy "${from}": ${rv_file_why(e)}.`);
    }
    if (info.isSymbolicLink()) {
        try {
            rv_fs.symlinkSync(rv_fs.readlinkSync(from), to);
        } catch (e) {
            rv_stop(w, null, `I couldn't copy the link to "${to}": ${rv_file_why(e)}.`);
        }
        return;
    }
    if (info.isFile()) {
        try {
            rv_fs.copyFileSync(from, to);
            rv_fs.chmodSync(to, info.mode & 0o777);
        } catch (e) {
            rv_stop(w, null, `I couldn't copy to "${to}": ${rv_file_why(e)}.`);
        }
        return;
    }
    if (!info.isDirectory())
        rv_stop(w, null, `files.copy can only copy files, folders and links, but "${from}" is a special file (like a pipe or a device).`);
    try {
        rv_fs.mkdirSync(to);
    } catch (e) {
        if (e.code !== "EEXIST") rv_stop(w, null, `I couldn't make the folder "${to}": ${rv_file_why(e)}.`);
    }
    for (const name of rv_fs.readdirSync(from)) rv_copy_tree(`${from}/${name}`, `${to}/${name}`, w);
}

function rv_files_copy(from, to, w) {
    rv_only_for_real("files.copy", w);
    const a = rv_path(from, "copy", w),
        b = rv_path(to, "copy", w);
    let x;
    try {
        x = rv_fs.statSync(a);
    } catch (e) {
        rv_stop(w, null, `I couldn't copy "${a}": ${rv_file_why(e)}.`);
    }
    const y = rv_stat_of(b);
    if (y && x.dev === y.dev && x.ino === y.ino) rv_stop(w, null, `files.copy can't copy "${a}" onto itself.`);
    if (x.isDirectory()) {
        const path = require("path");
        const real_a = rv_fs.realpathSync(a);
        const real_b = path.resolve(b);
        if (real_b === real_a || real_b.startsWith(real_a + "/")) rv_stop(w, null, `files.copy can't copy the folder "${a}" into itself.`);
    }
    rv_copy_tree(a, b, w);
    return null;
}

function rv_files_move(from, to, w) {
    rv_only_for_real("files.move", w);
    const a = rv_path(from, "move", w),
        b = rv_path(to, "move", w);
    try {
        rv_fs.renameSync(a, b);
    } catch (e) {
        if (e.code === "EXDEV") {
            // To another disk: copy it next to where it goes, give it its
            // name once it's whole, and only then delete the old one.
            const near = `${b.replace(/(.)\/+$/, "$1")}.moving-${process.pid}`;
            try {
                rv_fs.cpSync(a, near, { recursive: true, verbatimSymlinks: true });
                rv_fs.renameSync(near, b);
            } catch (why) {
                rv_fs.rmSync(near, { recursive: true, force: true });
                rv_stop(w, null, `I couldn't move "${a}" to "${b}": ${rv_file_why(why)}.`);
            }
            rv_fs.rmSync(a, { recursive: true });
            return null;
        }
        if (e.code === "EINVAL") rv_stop(w, null, `files.move can't move the folder "${a}" into itself.`);
        rv_stop(w, null, `I couldn't move "${a}" to "${b}": ${rv_file_why(e)}.`);
    }
    return null;
}

function rv_files_stat(path, fn, w) {
    const p = rv_path(path, fn, w);
    try {
        return rv_fs.statSync(p);
    } catch (e) {
        rv_stop(w, null, `files.${fn} couldn't look at "${p}": ${rv_file_why(e)}.`);
    }
}

const rv_files_modified = (path, w) => rv_dec(rv_files_stat(path, "modified", w).mtimeMs / 1000);

function rv_files_size(path, w) {
    const info = rv_files_stat(path, "size", w);
    if (info.isDirectory()) rv_stop(w, null, `files.size is for files, but "${path}" is a folder.`);
    return info.size;
}

function rv_files_full_path(path, w) {
    rv_need_files("full_path", w);
    try {
        return rv_fs.realpathSync(rv_path(path, "full_path", w));
    } catch (e) {
        return null;
    }
}

function rv_files_temp_folder(w) {
    rv_need_files("temp_folder", w);
    const base = (typeof process !== "undefined" && process.env.TMPDIR) || "/tmp";
    try {
        return rv_fs.mkdtempSync(`${base}/rove-`);
    } catch (e) {
        rv_stop(w, null, `I couldn't make a temporary folder: ${rv_file_why(e)}.`);
    }
}

function rv_files_delete_folder(path, w) {
    rv_only_for_real("files.delete_folder", w);
    const p = rv_path(path, "delete_folder", w);
    let real = null;
    try {
        real = rv_fs.realpathSync(p);
    } catch (e) {}
    const top = real === "/";
    const is_home = real !== null && real === process.env.HOME;
    if (top || is_home) rv_stop(w, null, `files.delete_folder won't delete "${p}": it's ${top ? "the whole disk" : "your home folder"}.`);
    let info;
    try {
        info = rv_fs.lstatSync(p);
    } catch (e) {
        rv_stop(w, null, `I couldn't delete "${p}": ${rv_file_why(e)}.`);
    }
    if (!info.isDirectory()) rv_stop(w, "use files.delete for a file.", `files.delete_folder needs a folder, but "${p}" isn't one.`);
    try {
        rv_fs.rmSync(p, { recursive: true });
    } catch (e) {
        rv_stop(w, null, `I couldn't delete "${p}": ${rv_file_why(e)}.`);
    }
    return null;
}

function rv_snapshot_path(seen, path, outer = []) {
    const info = rv_stat_of(path);
    if (!info || outer.includes(`${info.dev} ${info.ino}`)) return;
    const inside = [...outer, `${info.dev} ${info.ino}`];
    if (!info.isDirectory()) {
        seen.set(path, `${info.mtimeMs} ${info.size}`);
        return;
    }
    seen.set(path, "folder");
    let names = [];
    try {
        names = rv_fs.readdirSync(path);
    } catch (e) {}
    for (const name of names) rv_snapshot_path(seen, `${path}/${name}`, inside);
}

function rv_snapshot_paths(paths) {
    const seen = new Map();
    if (typeof paths === "string") rv_snapshot_path(seen, paths);
    else for (const p of paths.items) rv_snapshot_path(seen, p);
    return seen;
}

function rv_sleep_ms(ms) {
    if (ms <= 0) return;
    Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
}

function rv_files_wait_for_change(paths, seconds, w) {
    rv_need_files("wait_for_change", w);
    if (paths instanceof RvList) {
        for (const p of paths.items)
            if (typeof p !== "string") rv_stop(w, null, `files.wait_for_change needs paths as text, but got ${rv_brief(p)}.`);
            else rv_uncut_text(p, "a path", w);
    } else if (typeof paths !== "string") {
        rv_stop(w, null, `files.wait_for_change needs a path or a list of paths, but got ${rv_brief(paths)}.`);
    } else rv_uncut_text(paths, "a path", w);
    if (!rv_is_number(seconds) || rv_as_double(seconds) < 0)
        rv_stop(w, null, `files.wait_for_change needs 0 or more seconds, but got ${rv_brief(seconds)}.`);
    const limit = rv_as_double(seconds),
        started = rv_now();
    let before = rv_snapshot_paths(paths);
    for (;;) {
        rv_flush();
        rv_sleep_ms(100);
        const now = rv_snapshot_paths(paths);
        const changed = [];
        for (const [k, v] of now) if (before.get(k) !== v) changed.push(k);
        for (const k of before.keys()) if (!now.has(k)) changed.push(k);
        if (changed.length) return new RvList(changed);
        if (limit > 0 && rv_now() - started >= limit) return new RvList(changed);
        before = now;
    }
}

// ------------------------------------------------------------ time

const rv_started_at = rv_now();
const rv_time_now = (w) => rv_dec(rv_now() - rv_started_at);
const rv_time_seconds = (w) => rv_dec(Date.now() / 1000);

function rv_time_sleep(seconds, w) {
    if (!rv_is_number(seconds)) rv_stop(w, null, `time.sleep needs a number of seconds, but got ${rv_type_name(seconds)}.`);
    const d = rv_as_double(seconds);
    if (d < 0) rv_stop(w, null, `time.sleep can't wait a negative time (${rv_brief(seconds)} seconds).`);
    rv_flush();
    if (typeof SharedArrayBuffer === "undefined" || !rv_node) rv_stop(w, "wait with page.after(seconds, then) or page.every(seconds, then) from the page package.", "time.sleep doesn't work in a web browser, which mustn't stop the page.");
    rv_sleep_ms(d * 1000);
    return null;
}

// A moment as a calendar date and clock time, in a time zone.
const RV_WEEKDAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const RV_MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

// The zone of a date, named by its distance from UTC: "UTC", "UTC+05:30",
// "UTC-08:00", the same on every computer and in every browser.
function rv_zone_text(offset_minutes) {
    if (offset_minutes === 0) return "UTC";
    const m = Math.abs(offset_minutes);
    const two = (n) => String(n).padStart(2, "0");
    return `UTC${offset_minutes < 0 ? "-" : "+"}${two(Math.floor(m / 60))}:${two(m % 60)}`;
}

function rv_time_date(seconds, zone, w) {
    if (!rv_is_number(seconds)) rv_stop(w, "like time.date(time.seconds())", `time.date needs a number of seconds since 1970, but got ${rv_brief(seconds)}.`);
    if (typeof zone !== "string") rv_stop(w, 'like <zone: "Asia/Kolkata">, "UTC" or "local"', `the zone setting needs text, but got ${rv_brief(zone)}.`);
    rv_uncut_text(zone, "a time zone", w);
    // What a browser's dates can hold, about 270,000 years either way.
    if (!(Math.abs(rv_as_double(seconds)) <= 8.64e12))
        rv_stop(w, "seconds, not milliseconds: divide those by 1000.",
            `time.date needs a moment less than 8640000000000 seconds from 1970, but got ${rv_brief(seconds)}.`);
    const ms = Math.floor(rv_as_double(seconds)) * 1000;
    let format;
    try {
        format = new Intl.DateTimeFormat("en-US", {
            timeZone: zone === "local" ? undefined : zone,
            hourCycle: "h23",
            year: "numeric", month: "numeric", day: "numeric",
            hour: "numeric", minute: "numeric", second: "numeric",
        });
    } catch (e) {
        rv_stop(w, 'a name from the time zone database, like "Europe/London" or "Asia/Kolkata", or "UTC" or "local".', `I don't know a time zone called "${zone}".`);
    }
    const parts = {};
    for (const p of format.formatToParts(new Date(ms))) parts[p.type] = p.value;
    const y = Number(parts.year), mo = Number(parts.month), d = Number(parts.day);
    const h = Number(parts.hour) % 24, mi = Number(parts.minute), s = Number(parts.second);
    const as_utc = Date.UTC(y, mo - 1, d, h, mi, s);
    const day_number = Math.round((Date.UTC(y, mo - 1, d) - Date.UTC(y, 0, 1)) / 86400000) + 1;
    const offset = Math.round((as_utc - ms) / 60000);
    return rv_fields_dict({
        year: y, month: mo, day: d, hour: h, minute: mi, second: s,
        weekday: RV_WEEKDAYS[new Date(Date.UTC(y, mo - 1, d)).getUTCDay()],
        month_name: RV_MONTHS[mo - 1],
        day_of_year: day_number,
        zone: rv_zone_text(offset),
        offset_minutes: offset,
    });
}

// ------------------------------------------------------------ board

// The pins of a microcontroller board. JavaScript never runs on a board,
// so, as in C on a computer, it pretends: what's written is kept, and what's
// read is what board.pretend said.
const rv_pretend_pins = new Map();

function rv_board_pin(pin, fn, w) {
    let p = typeof pin === "number" && pin === Math.floor(pin) ? BigInt(pin) : pin;
    if (typeof p !== "bigint" || p < 0n || p > 255n)
        rv_stop(w, "pins are numbered from 0; the board's pinout picture shows which is which.",
            `board.${fn} needs a pin number from 0 to 255, but got ${rv_brief(pin)}.`);
    return Number(p);
}
const rv_pretend = (p) => rv_pretend_pins.get(p) ?? 0;

function rv_board_output(pin, w) { rv_board_pin(pin, "output", w); return null; }
function rv_board_input(pin, pull, w) {
    const p = rv_board_pin(pin, "input", w);
    if (pull === 1 && rv_pretend(p) === 0) rv_pretend_pins.set(p, 1);
    return null;
}
function rv_board_write(pin, on, w) {
    const p = rv_board_pin(pin, "write", w);
    let level;
    if (typeof on === "boolean") level = on ? 1 : 0;
    else if (on === 0n || on === 1n) level = Number(on);
    else rv_stop(w, null, `board.write needs true (on) or false (off), but got ${rv_brief(on)}.`);
    rv_pretend_pins.set(p, level);
    return null;
}
function rv_board_read(pin, w) { return rv_pretend(rv_board_pin(pin, "read", w)) !== 0; }
function rv_board_analog_read(pin, w) {
    const v = rv_pretend(rv_board_pin(pin, "analog_read", w));
    return v === Math.floor(v) ? BigInt(v) : v;
}
function rv_board_analog_write(pin, level, w) {
    const p = rv_board_pin(pin, "analog_write", w);
    const l = typeof level === "number" && level === Math.floor(level) ? BigInt(level) : level;
    if (typeof l !== "bigint" || l < 0n || l > 255n)
        rv_stop(w, "0 is off, 255 fully on, 128 about half.", `board.analog_write needs a level from 0 to 255, but got ${rv_brief(level)}.`);
    rv_pretend_pins.set(p, Number(l));
    return null;
}
const rv_board_led = (w) => 13n;
const rv_board_on_board = (w) => false;
function rv_board_pretend(pin, value, w) {
    const p = rv_board_pin(pin, "pretend", w);
    if (typeof value === "boolean") rv_pretend_pins.set(p, value ? 1 : 0);
    else if (rv_is_number(value)) rv_pretend_pins.set(p, rv_as_double(value));
    else rv_stop(w, null, `board.pretend needs true, false or a number, but got ${rv_brief(value)}.`);
    return null;
}

// ------------------------------------------------------------ random

// splitmix64, as in C, so random.seed gives the same numbers either way.
let rv_random_state = 0n;
let rv_random_seeded = false;
const RV_U64 = (1n << 64n) - 1n;

function rv_random_next() {
    if (!rv_random_seeded) {
        rv_random_state = (BigInt(Math.floor(Date.now() / 1000)) * 1000000007n) ^ BigInt(Math.floor(Math.random() * 1e9));
        rv_random_state &= RV_U64;
        rv_random_seeded = true;
    }
    rv_random_state = (rv_random_state + 0x9e3779b97f4a7c15n) & RV_U64;
    let z = rv_random_state;
    z = ((z ^ (z >> 30n)) * 0xbf58476d1ce4e5b9n) & RV_U64;
    z = ((z ^ (z >> 27n)) * 0x94d049bb133111ebn) & RV_U64;
    return z ^ (z >> 31n);
}

function rv_random_below(n) {
    const limit = RV_U64 - (RV_U64 % n);
    let x;
    do x = rv_random_next();
    while (x >= limit);
    return x % n;
}

function rv_random_token(bytes, w) {
    if (!rv_is_whole(bytes) || bytes < 1 || bytes > 1024)
        rv_stop(w, null, `random.token needs a whole number of bytes from 1 to 1024, but got ${rv_brief(bytes)}.`);
    const raw = new Uint8Array(Number(bytes));
    globalThis.crypto.getRandomValues(raw);
    return Array.from(raw, (b) => b.toString(16).padStart(2, "0")).join("");
}

function rv_random_seed(n, w) {
    if (!rv_is_whole(n)) rv_stop(w, null, `random.seed needs a whole number, but got ${rv_brief(n)}.`);
    rv_random_state = BigInt.asUintN(64, rv_big(n));
    rv_random_seeded = true;
    return null;
}

// The next decimal down.
function rv_just_below(d) {
    if (d === 0) return -Number.MIN_VALUE;
    const view = new DataView(new ArrayBuffer(8));
    view.setFloat64(0, d);
    view.setBigInt64(0, view.getBigInt64(0) + (d > 0 ? -1n : 1n));
    return view.getFloat64(0);
}

function rv_random_number(low, high, w) {
    if (!rv_is_number(low) || !rv_is_number(high))
        rv_stop(w, null, `random.number needs two numbers, but got ${rv_brief(low)} and ${rv_brief(high)}.`);
    const a = rv_as_double(low),
        b = rv_as_double(high);
    if (a > b) rv_stop(w, null, `random.number needs low to be no bigger than high, but got ${rv_brief(low)} and ${rv_brief(high)}.`);
    const number = a + (b - a) * (Number(rv_random_next() >> 11n) / 9007199254740992.0);
    // Rounding can reach high, which isn't one of them.
    return rv_dec(number >= b && b > a ? rv_just_below(b) : number);
}

function rv_random_whole(low, high, w) {
    if (!rv_is_whole(low) || !rv_is_whole(high))
        rv_stop(w, null, `random.whole needs two whole numbers, but got ${rv_brief(low)} and ${rv_brief(high)}.`);
    const a = rv_big(low),
        b = rv_big(high);
    if (a > b) rv_stop(w, null, `random.whole needs low to be no bigger than high, but got ${rv_brief(low)} and ${rv_brief(high)}.`);
    const span = BigInt.asUintN(64, b - a + 1n);
    if (span === 0n) return rv_whole(BigInt.asIntN(64, rv_random_next()), w);
    return rv_whole(BigInt.asIntN(64, a + rv_random_below(span)), w);
}

function rv_random_pick(items, w) {
    if (!(items instanceof RvList)) rv_stop(w, null, `random.pick needs a list, but got ${rv_type_name(items)}.`);
    if (items.items.length === 0) rv_stop(w, null, "random.pick can't pick from an empty list.");
    return items.items[Number(rv_random_below(BigInt(items.items.length)))];
}

function rv_random_shuffle(items, w) {
    if (!(items instanceof RvList)) rv_stop(w, null, `random.shuffle needs a list, but got ${rv_type_name(items)}.`);
    const out = rv_may_change(items) ? items : new RvList(items.items.slice());
    const a = out.items;
    for (let i = a.length - 1; i > 0; i--) {
        const j = Number(rv_random_below(BigInt(i + 1)));
        const t = a[i];
        a[i] = a[j];
        a[j] = t;
    }
    return out;
}

// ------------------------------------------------------------ system

let rv_args = [];

const rv_system_args = (w) => new RvList(rv_args.slice());

function rv_system_env(name, w) {
    if (typeof name !== "string") rv_stop(w, null, `system.env needs a name as text, but got ${rv_type_name(name)}.`);
    rv_uncut_text(name, "an environment variable's name", w);
    if (typeof process === "undefined" || !process.env) return null;
    const value = process.env[name];
    return value === undefined ? null : value;
}

function rv_system_exit(code, w) {
    if (!rv_is_whole(code) || code < 0 || code > 255)
        rv_stop(w, "0 means it went fine; 1 to 255 say something went wrong.", `system.exit needs a whole number from 0 to 255, but got ${rv_brief(code)}.`);
    throw new RvExit(Number(code));
}

const rv_system_is_testing = (w) => rv_testing;
const rv_system_is_terminal = (w) => rv_node && !!process.stdout.isTTY;

const RV_RUN_OPTIONS = ["input", "seconds", "folder", "env", "memory", "most_output", "keep_input_open", "terminal", "passthrough"];

function rv_option(d, name) {
    return d.get(name);
}

function rv_simple_command(text) {
    if (/[|&;()`\n]/.test(text)) return false;
    const word = text.replace(/^[ \t]+/, "").split(/[ \t]/)[0];
    if (!word || word.includes("=")) return false;
    const builtins = ["exit", "cd", "export", "set", "unset", "read", "eval", "source", ".", "alias", "if", "for", "while", "until", "case", "{", "!", "return", "shift", "trap", "wait", "ulimit", "umask", "exec", "command", "type"];
    return !builtins.includes(word);
}

function rv_command_words(command, w) {
    if (typeof command === "string") rv_uncut_text(command, "a command", w);
    if (typeof command === "string") return ["/bin/sh", "-c", rv_simple_command(command) ? "exec " + command : command];
    if (!(command instanceof RvList) || command.items.length === 0)
        rv_stop(w, 'like system.run("ls -l", {}) or system.run(["ls", "-l"], {})', `system.run needs the command as text or a list of text, but got ${rv_brief(command)}.`);
    for (const word of command.items)
        if (typeof word !== "string") rv_stop(w, null, `every part of the command needs to be text, but got ${rv_brief(word)}.`);
        else rv_uncut_text(word, "a command", w);
    return command.items.slice();
}

function rv_job_setup(command, options, w) {
    const job = { command, words: rv_command_words(command, w), input: "", seconds: 0, folder: null, env: null, passthrough: false };
    if (options === null) return job;
    if (!(options instanceof RvDict))
        rv_stop(w, 'like {"input": "Mia\\n", "seconds": 2}', `system.run needs its options as a dictionary, but got ${rv_brief(options)}.`);
    for (const key of options.keys())
        if (typeof key !== "string" || !RV_RUN_OPTIONS.includes(key))
            rv_stop(w, 'the options are: "input", "seconds", "folder", "env", "memory", "most_output", "keep_input_open", "terminal" and "passthrough".', `system.run doesn't have an option called ${rv_brief(key)}.`);
    const input = rv_option(options, "input"),
        seconds = rv_option(options, "seconds"),
        folder = rv_option(options, "folder"),
        env = rv_option(options, "env"),
        passthrough = rv_option(options, "passthrough"),
        terminal = rv_option(options, "terminal");
    if (passthrough !== undefined) {
        if (typeof passthrough !== "boolean") rv_stop(w, null, `the "passthrough" option needs true or false, but got ${rv_brief(passthrough)}.`);
        job.passthrough = passthrough;
    }
    if (terminal !== undefined && typeof terminal !== "boolean") rv_stop(w, null, `the "terminal" option needs true or false, but got ${rv_brief(terminal)}.`);
    if (input !== undefined) {
        if (typeof input !== "string") rv_stop(w, null, `the "input" option needs text, but got ${rv_brief(input)}.`);
        job.input = input;
    }
    if (seconds !== undefined) {
        if (!rv_is_number(seconds) || rv_as_double(seconds) < 0) rv_stop(w, null, `the "seconds" option needs 0 or more seconds, but got ${rv_brief(seconds)}.`);
        job.seconds = rv_as_double(seconds);
    }
    const most = rv_option(options, "most_output");
    if (most !== undefined) {
        if (!rv_is_number(most) || !(rv_as_double(most) > 0))
            rv_stop(w, null, `the "most_output" option needs a number of megabytes, more than 0, but got ${rv_brief(most)}.`);
        job.most_output = rv_as_double(most) * 1048576;
    }
    if (folder !== undefined) {
        if (typeof folder !== "string") rv_stop(w, null, `the "folder" option needs a path as text, but got ${rv_brief(folder)}.`);
        job.folder = rv_uncut_text(folder, "a path", w);
    }
    if (env !== undefined && env !== null) {
        if (!(env instanceof RvDict)) rv_stop(w, 'like "env": {"LANG": "C"}', `the "env" option needs a dictionary, but got ${rv_brief(env)}.`);
        job.env = Object.assign({}, process.env);
        for (const [name, value] of env.pairs()) {
            if (typeof name !== "string" || name.length === 0 || name.includes("="))
                rv_stop(w, null, `an environment variable's name must be text without "=", but got ${rv_brief(name)}.`);
            rv_uncut_text(name, "an environment variable's name", w);
            if (value === null) delete job.env[name];
            else job.env[name] = rv_uncut_text(typeof value === "string" ? value : rv_show(value, false), "an environment variable", w);
        }
    }
    return job;
}

const rv_round_to = (x, step) => Math.round(x / step) * step;

function rv_run_job(job) {
    const child = require("child_process");
    rv_flush();
    const started = rv_now();
    if (job.passthrough) rv_ask_main({rove_ask: "interrupts", on: true}); // Ctrl-C is for the program
    const got = child.spawnSync(job.words[0], job.words.slice(1), {
        input: job.input,
        cwd: job.folder || undefined,
        env: rv_child_env(job.env),
        timeout: job.seconds > 0 ? job.seconds * 1000 : undefined,
        maxBuffer: job.most_output || 1 << 30,
        stdio: job.passthrough ? ["pipe", "inherit", "inherit"] : "pipe",
    });
    if (job.passthrough) rv_ask_main({rove_ask: "interrupts", on: false});
    const seconds = rv_now() - started;
    const timed_out = !!(got.error && got.error.code === "ETIMEDOUT");
    const output_cut = !!(job.most_output && got.error && got.error.code === "ENOBUFS");
    const d = new RvDict([]);
    const put = (k, v) => rv_dict_put(d, k, v);
    put("output", got.stdout ? got.stdout.toString("utf8") : "");
    let errors = got.stderr ? got.stderr.toString("utf8") : "";
    const failed = got.error && !timed_out && !output_cut && got.status === null && !got.signal ? got.error : null;
    if (failed) {
        // Node says ENOENT for a missing folder too.
        const no_folder = job.folder && !rv_fs.existsSync(job.folder);
        errors = no_folder
            ? `I couldn't go into the folder "${job.folder}": there's no folder with that name.\n`
            : `I couldn't start "${job.words[0]}": ${failed.code === "ENOENT" ? "there's no program with that name" : failed.code === "EACCES" ? "this program isn't allowed to use it" : failed.message}.\n`;
    }
    put("errors", errors);
    const signal = !timed_out && !output_cut && got.signal ? got.signal : null;
    let code = null;
    if (!timed_out && !output_cut) {
        if (got.status !== null) code = got.status;
        else if (got.signal) code = 128 + (require("os").constants.signals[got.signal] || 0);
        else if (got.error) code = 127;
    }
    put("code", code);
    put("timed_out", timed_out);
    put("output_cut", output_cut);
    put("signal", signal);
    put("seconds", rv_dec(rv_round_to(seconds, 0.001)));
    put("cpu_seconds", rv_dec(0));
    put("memory", rv_dec(0));
    put("input_used", rv_byte_length(job.input));
    // Node stops the program itself and can't see what it was doing then,
    // so this says nothing rather than guess (rove run reads it from /proc).
    put("stopped_while", null);
    return d;
}

function rv_system_run(command, options, w) {
    rv_only_for_real("system.run", w);
    if (!rv_node) rv_stop(w, null, "system.run doesn't work in a web browser yet.");
    return rv_run_job(rv_job_setup(command, options, w));
}

function rv_system_run_all(jobs, at_once, w) {
    rv_only_for_real("system.run_all", w);
    if (!rv_node) rv_stop(w, null, "system.run_all doesn't work in a web browser yet.");
    if (!(jobs instanceof RvList))
        rv_stop(w, 'like system.run_all([{"command": "ls"}, {"command": ["echo", "hi"]}], 0)', `system.run_all needs a list of jobs, but got ${rv_brief(jobs)}.`);
    if (!rv_is_whole(at_once) || at_once < 0)
        rv_stop(w, "0 runs as many at once as the computer has processors.", `system.run_all needs how many to run at once as a whole number, 0 or more, but got ${rv_brief(at_once)}.`);
    const all = jobs.items.map((item, i) => {
        if (typeof item === "string" || item instanceof RvList) return rv_job_setup(item, null, w);
        if (!(item instanceof RvDict))
            rv_stop(w, 'like {"command": ["python3", "hello.py"], "input": "Mia\\n"}', `each job for system.run_all is a command or a dictionary, but job ${i} is ${rv_brief(item)}.`);
        const command = item.get("command");
        if (command === undefined) rv_stop(w, null, `job ${i} for system.run_all doesn't say its "command".`);
        const options = new RvDict([]);
        for (const [key, value] of item.pairs()) if (key !== "command") options.put(key, value);
        return rv_job_setup(command, options, w);
    });
    return new RvList(
        all.map((job) => {
            const d = rv_run_job(job);
            rv_dict_put(d, "command", job.command);
            return d;
        })
    );
}


// ---------------------------------------- the program's own surroundings
//
// What a command-line tool or a shell needs besides running programs. Node
// runs everything here through child_process, so pipes and background jobs
// go through /bin/sh, and Ctrl-C is left to the terminal.

let rv_input_has_ended = false; // set by rv_input at the end of the input

const rv_system_input_ended = (w) => rv_input_has_ended;

function rv_system_needs_node(name, w) {
    if (!rv_node) rv_stop(w, null, `${name} doesn't work in a web browser yet.`);
}

function rv_system_folder(w) {
    rv_system_needs_node("system.folder", w);
    return process.cwd();
}

function rv_system_change_folder(path, w) {
    rv_system_needs_node("system.change_folder", w);
    if (typeof path !== "string") rv_stop(w, 'like system.change_folder("photos")', `system.change_folder needs a path as text, but got ${rv_brief(path)}.`);
    rv_uncut_text(path, "a path", w);
    const failed = rv_ask_main({rove_ask: "chdir", path});
    if (failed) {
        const why = failed === 1 ? "there's no folder with that name" : failed === 2 ? "that's a file, not a folder" : "it can't be opened";
        rv_stop(w, failed === 1 ? "files.exists(path) tells you first whether it's there." : null, `I couldn't go into the folder "${path}": ${why}.`);
    }
    return null;
}

function rv_system_set_env(name, value, w) {
    rv_system_needs_node("system.set_env", w);
    if (typeof name !== "string" || name.length === 0 || name.includes("="))
        rv_stop(w, 'like system.set_env("LANG", "C")', `system.set_env needs a name as text, without "=", but got ${rv_brief(name)}.`);
    rv_uncut_text(name, "an environment variable's name", w);
    if (value === null) delete process.env[name];
    else process.env[name] = rv_uncut_text(typeof value === "string" ? value : rv_show(value, false), "an environment variable", w);
    return null;
}

function rv_system_ignore_interrupts(on, w) {
    rv_system_needs_node("system.ignore_interrupts", w);
    if (typeof on !== "boolean") rv_stop(w, null, `system.ignore_interrupts needs true or false, but got ${rv_brief(on)}.`);
    if (on !== rv_interrupts_ignored) rv_ask_main({rove_ask: "interrupts", on});
    rv_interrupts_ignored = on;
    return null;
}
let rv_interrupts_ignored = false;
function rv_no_interrupt() {}


// Ask the main thread to do something only it may do, and wait for its
// answer (0 when it went fine). On the main thread, do it here.
function rv_ask_main(request) {
    const threads = require("worker_threads");
    if (threads.isMainThread) {
        if (request.rove_ask === "chdir") {
            try {
                process.chdir(request.path);
            } catch (e) {
                return e.code === "ENOENT" ? 1 : e.code === "ENOTDIR" ? 2 : 3;
            }
        } else if (request.rove_ask === "interrupts") {
            rv_main_ignoring += request.on ? 1 : -1;
            if (rv_main_ignoring === 1 && request.on) process.on("SIGINT", rv_no_interrupt);
            if (rv_main_ignoring === 0) process.removeListener("SIGINT", rv_no_interrupt);
        }
        return 0;
    }
    const answer = new SharedArrayBuffer(4);
    threads.parentPort.postMessage(Object.assign({answer}, request));
    const cell = new Int32Array(answer);
    Atomics.wait(cell, 0, 0);
    return Atomics.load(cell, 0) - 1;
}
let rv_main_ignoring = 0;

// The environment for a program we start. `rove test` marks the program
// it runs with ROVE_TESTING; a program that one starts isn't the one being
// tested, so the mark doesn't go on to it.
function rv_child_env(env) {
    const copy = Object.assign({}, env || process.env);
    delete copy.ROVE_TESTING;
    delete copy.ROVE_PROVED;
    delete copy.ROVE_EXAMPLES;
    delete copy.ROVE_TEST_ONLY;
    return copy;
}

// A word for /bin/sh, in single quotes so nothing in it is special.
const rv_sh_quote = (word) => "'" + word.replace(/'/g, "'\\''") + "'";

function rv_wiring_setup(options, who, allowed, w) {
    const wiring = {from: null, to: null, errors_to: null, errors_with_output: false, append: false, capture: false, folder: null, env: null};
    if (options === null) return wiring;
    if (!(options instanceof RvDict)) rv_stop(w, 'like {"to": "out.txt"}, or {} for none', `${who} needs its options as a dictionary, but got ${rv_brief(options)}.`);
    for (const key of options.keys())
        if (typeof key !== "string" || !allowed.includes(key)) {
            const listed = allowed.map((a) => `"${a}"`);
            rv_stop(w, `the options are: ${listed.slice(0, -1).join(", ")} and ${listed[listed.length - 1]}.`, `${who} doesn't have an option called ${rv_brief(key)}.`);
        }
    for (const name of ["from", "to", "folder"]) {
        const v = rv_option(options, name);
        if (v === undefined) continue;
        if (typeof v !== "string") rv_stop(w, null, `the "${name}" option needs a path as text, but got ${rv_brief(v)}.`);
        wiring[name] = rv_uncut_text(v, "a path", w);
    }
    const errors_to = rv_option(options, "errors_to");
    if (errors_to !== undefined) {
        if (typeof errors_to !== "string") rv_stop(w, '"output" sends errors where the output goes; anything else is a file\'s path.', `the "errors_to" option needs text, but got ${rv_brief(errors_to)}.`);
        if (errors_to === "output") wiring.errors_with_output = true;
        else wiring.errors_to = rv_uncut_text(errors_to, "a path", w);
    }
    for (const name of ["append", "capture"]) {
        const v = rv_option(options, name);
        if (v === undefined) continue;
        if (typeof v !== "boolean") rv_stop(w, null, `the "${name}" option needs true or false, but got ${rv_brief(v)}.`);
        wiring[name] = v;
    }
    if (wiring.capture && wiring.to)
        rv_stop(w, 'keep "to" to write the output to a file, or "capture" to get it back as text.', 'the "capture" and "to" options can\'t go together.');
    const env = rv_option(options, "env");
    if (env !== undefined && env !== null) wiring.env = rv_job_setup(["true"], rv_fields_dict({env}), w).env;
    return wiring;
}

function rv_fields_dict(fields) {
    const d = new RvDict([]);
    for (const k in fields) rv_dict_put(d, k, fields[k]);
    return d;
}

// The redirects for /bin/sh that wiring asks for.
function rv_wiring_redirects(wiring, first, last) {
    let r = "";
    if (first && wiring.from !== null) r += " <" + rv_sh_quote(wiring.from);
    if (last && wiring.to !== null) r += (wiring.append ? " >>" : " >") + rv_sh_quote(wiring.to);
    if (wiring.errors_with_output) r += " 2>&1";
    else if (wiring.errors_to !== null) r += " 2>>" + rv_sh_quote(wiring.errors_to);
    return r;
}

function rv_signal_of_code(code) {
    if (code <= 128) return null;
    const signals = require("os").constants.signals;
    for (const name in signals) if (signals[name] === code - 128) return name;
    return null;
}

// Is there a program by this name, on the PATH or at this path?
function rv_program_found(name, wiring) {
    const fs = require("fs"), path = require("path");
    const runnable = (p) => {
        try {
            fs.accessSync(p, fs.constants.X_OK);
            return fs.statSync(p).isFile();
        } catch (e) {
            return false;
        }
    };
    if (name.includes("/")) return runnable(path.resolve(wiring.folder || ".", name));
    const env = wiring.env || process.env;
    return (env.PATH || "").split(":").some((dir) => runnable(path.join(dir || ".", name)));
}

const RV_PIPELINE_OPTIONS = ["from", "to", "append", "errors_to", "capture", "folder", "env"];

function rv_system_pipeline(commands, options, w) {
    rv_only_for_real("system.pipeline", w);
    rv_system_needs_node("system.pipeline", w);
    if (!(commands instanceof RvList) || commands.items.length === 0)
        rv_stop(w, 'like system.pipeline([["ls"], ["grep", "txt"]], {})', `system.pipeline needs a list of commands, but got ${rv_brief(commands)}.`);
    const words = commands.items.map((c) => rv_command_words(c, w));
    const wiring = rv_wiring_setup(options, "system.pipeline", RV_PIPELINE_OPTIONS, w);
    const fs = require("fs"), path = require("path"), os = require("os");
    if (wiring.errors_to !== null && !wiring.append) fs.writeFileSync(wiring.errors_to, "");
    const codes_dir = fs.mkdtempSync(path.join(os.tmpdir(), "rove-pipe-"));
    const n = words.length;
    // Each program in { }, writing its exit code to a file of its own.
    // A program that isn't there is reported the way rove run does, and
    // the rest still run, as in a shell.
    let problems = "";
    const parts = words.map((ws, i) => {
        const code_file = rv_sh_quote(path.join(codes_dir, String(i)));
        if (!rv_program_found(ws[0], wiring)) {
            problems += `I couldn't start "${ws[0]}": there's no program with that name\n`;
            return `{ (exit 127); echo $? >${code_file}; }`;
        }
        return `{ ${ws.map(rv_sh_quote).join(" ")}${rv_wiring_redirects(wiring, i === 0, i === n - 1)}; echo $? >${code_file}; }`;
    });
    if (problems && !wiring.capture) {
        rv_flush();
        process.stderr.write(problems);
    }
    rv_flush();
    rv_keys_pause();
    const started = rv_now();
    rv_ask_main({rove_ask: "interrupts", on: true}); // Ctrl-C is for the programs
    const got = require("child_process").spawnSync("/bin/sh", ["-c", parts.join(" | ")], {
        cwd: wiring.folder || undefined,
        env: rv_child_env(wiring.env),
        maxBuffer: 1 << 30,
        stdio: ["inherit", wiring.capture ? "pipe" : "inherit", "inherit"],
    });
    rv_ask_main({rove_ask: "interrupts", on: false});
    const codes = [];
    // A program stopped by a signal took the shell with it, before it
    // could write its code: then the shell's own ending tells.
    const fallback = got.signal ? 128 + (require("os").constants.signals[got.signal] || 0) : got.status === null ? 127 : got.status;
    for (let i = 0; i < n; i++) {
        let code = fallback;
        try {
            code = Number(fs.readFileSync(path.join(codes_dir, String(i)), "utf8").trim());
        } catch (e) {}
        codes.push(code);
    }
    fs.rmSync(codes_dir, {recursive: true, force: true});
    const last = codes[n - 1];
    return rv_fields_dict({
        code: last,
        signal: rv_signal_of_code(last),
        codes: new RvList(codes),
        output: wiring.capture && got.stdout ? got.stdout.toString("utf8") : "",
        errors: problems,
        seconds: rv_dec(rv_round_to(rv_now() - started, 0.001)),
        stopped: null,
    });
}

// Background jobs: each runs under /bin/sh, which writes its exit code to
// a file when it ends, so system.wait can see it without Node's event loop.
const rv_background = [];
const RV_START_OPTIONS = ["from", "to", "append", "errors_to", "folder", "env"];

function rv_system_start(command, options, w) {
    rv_only_for_real("system.start", w);
    rv_system_needs_node("system.start", w);
    const piped = command instanceof RvList && command.items.length > 0 && command.items[0] instanceof RvList;
    const words = (piped ? command.items : [command]).map((c) => rv_command_words(c, w));
    const wiring = rv_wiring_setup(options, "system.start", RV_START_OPTIONS, w);
    const missing = words.filter((ws) => !rv_program_found(ws[0], wiring)).map((ws) => `I couldn't start "${ws[0]}": there's no program with that name`);
    if (missing.length === words.length) rv_stop(w, null, `${missing[missing.length - 1]}.`);
    if (missing.length) {
        rv_flush();
        process.stderr.write(missing.join("\n") + "\n");
    }
    const fs = require("fs"), path = require("path"), os = require("os");
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "rove-job-"));
    const code_file = path.join(dir, "code");
    const input = wiring.from !== null ? "" : " </dev/null";
    const line = words.map((ws) => ws.map(rv_sh_quote).join(" ")).join(" | ");
    const script = `{ ${line}; }${input}${rv_wiring_redirects(wiring, true, true)}; echo $? >${rv_sh_quote(code_file + ".part")}; mv ${rv_sh_quote(code_file + ".part")} ${rv_sh_quote(code_file)}`;
    rv_flush();
    const child = require("child_process").spawn("/bin/sh", ["-c", script], {
        cwd: wiring.folder || undefined,
        env: rv_child_env(wiring.env),
        detached: true,
        stdio: ["ignore", "inherit", "inherit"],
    });
    child.unref();
    rv_background.push({pid: child.pid, dir, code_file, started: rv_now(), result: null, command});
    return rv_background.length;
}

function rv_background_job(job, who, w) {
    if (!rv_is_whole(job) || job < 1 || job > rv_background.length)
        rv_stop(w, 'the number system.start gave back, or a pipeline\'s "stopped".', `${who} needs a job number, but got ${rv_brief(job)}.`);
    return rv_background[Number(job) - 1];
}

function rv_background_check(job) {
    if (job.result) return job.result;
    const fs = require("fs");
    let text;
    try {
        text = fs.readFileSync(job.code_file, "utf8");
    } catch (e) {
        return null;
    }
    const code = Number(text.trim());
    job.result = rv_fields_dict({code, signal: rv_signal_of_code(code), seconds: rv_dec(rv_round_to(rv_now() - job.started, 0.001)), command: job.command, stopped: null});
    fs.rmSync(job.dir, {recursive: true, force: true});
    return job.result;
}

const rv_pause = (seconds) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, seconds * 1000);

function rv_system_wait(job_number, seconds, w) {
    const job = rv_background_job(job_number, "system.wait", w);
    if (!rv_is_number(seconds) || rv_as_double(seconds) < 0)
        rv_stop(w, "0 waits as long as it takes.", `system.wait needs 0 or more seconds, but got ${rv_brief(seconds)}.`);
    const limit = rv_as_double(seconds), until = rv_now() + limit;
    for (;;) {
        const result = rv_background_check(job);
        if (result) {
            job.told = true;
            return result;
        }
        if (limit > 0 && rv_now() >= until) return null;
        rv_pause(0.01);
    }
}

function rv_system_end(job_number, w) {
    const job = rv_background_job(job_number, "system.end", w);
    job.told = true;
    if (rv_background_check(job)) return job.result;
    try {
        process.kill(-job.pid, "SIGTERM");
    } catch (e) {}
    const until = rv_now() + 2;
    while (!rv_background_check(job)) {
        // The shell around it writes the code once the program has gone.
        // Node can't collect it while this code runs, so once it's ended it
        // waits as a "zombie": that counts as gone.
        let alive = true;
        try {
            const stat = require("fs").readFileSync(`/proc/${job.pid}/stat`, "utf8");
            alive = stat.slice(stat.lastIndexOf(")") + 2)[0] !== "Z";
        } catch (e) {
            try {
                process.kill(-job.pid, 0);
            } catch (e2) {
                alive = false;
            }
        }
        if (!alive) {
            job.result = rv_fields_dict({code: 143, signal: "SIGTERM", seconds: rv_dec(rv_round_to(rv_now() - job.started, 0.001)), command: job.command, stopped: null});
            require("fs").rmSync(job.dir, {recursive: true, force: true});
            break;
        }
        if (rv_now() >= until) {
            try {
                process.kill(-job.pid, "SIGKILL");
            } catch (e) {}
        }
        rv_pause(0.01);
    }
    return job.result;
}

// Under Node a job is never stopped: Ctrl-Z isn't passed on to programs,
// so resuming one in front is waiting for it, and in the background
// there's nothing to do.
function rv_system_resume(job_number, front, w) {
    const job = rv_background_job(job_number, "system.resume", w);
    if (typeof front !== "boolean")
        rv_stop(w, "true to wait for it with the terminal (like fg), false to let it run in the background (like bg).",
                `system.resume needs true or false after the job, but got ${rv_brief(front)}.`);
    if (!front) return null;
    return rv_system_wait(job_number, 0, w);
}

// The jobs that are running, and those that ended since the last look
// (each listed as done once).
function rv_system_jobs(w) {
    rv_system_needs_node("system.jobs", w);
    const list = [];
    rv_background.forEach((job, i) => {
        if (job.told) return;
        const result = rv_background_check(job);
        if (result) job.told = true;
        list.push(rv_fields_dict({
            job: i + 1,
            command: job.command,
            state: result ? "done" : "running",
            code: result ? rv_dict_get(result, "code", w) : null,
            signal: result ? rv_dict_get(result, "signal", w) : null,
        }));
    });
    return new RvList(list);
}

// ------------------------------------------------------------ keys
//
// system.read_key: one key at a time. The first call puts the terminal in
// key mode (nothing typed shows, Ctrl-C arrives as a key), through stty;
// input(), running a program and the end of the program put it back.

let rv_keys_before = null;

function rv_stty(args) {
    return require("child_process").spawnSync("stty", args, {stdio: [0, "pipe", "ignore"]});
}

function rv_keys_begin() {
    if (rv_keys_before !== null || !require("tty").isatty(0)) return;
    const saved = rv_stty(["-g"]);
    if (saved.status !== 0) return;
    rv_keys_before = saved.stdout.toString().trim();
    rv_stty(["-icanon", "-echo", "-isig", "-iexten", "-ixon", "-icrnl", "-inlcr", "min", "1", "time", "0"]);
    process.once("exit", rv_keys_pause);
}

function rv_keys_pause() {
    if (rv_keys_before === null) return;
    rv_stty([rv_keys_before]);
    rv_keys_before = null;
}

// One byte, or -1 at the end of the input. `soon`: give up after a tenth
// of a second at a terminal (the rest of an arrow key comes at once;
// Escape alone has no rest).
function rv_key_byte(soon) {
    const one = Buffer.alloc(1);
    if (soon && rv_keys_before !== null) rv_stty(["min", "0", "time", "1"]);
    let n;
    for (;;) {
        try {
            n = rv_fs.readSync(0, one, 0, 1, null);
            break;
        } catch (e) {
            if (e.code === "EAGAIN") continue;
            if (e.code === "EOF") {
                n = 0;
                break;
            }
            throw e;
        }
    }
    if (soon && rv_keys_before !== null) rv_stty(["min", "1", "time", "0"]);
    return n === 0 ? -1 : one[0];
}

const RV_KEY_TILDE = {1: "home", 2: "insert", 3: "delete", 4: "end", 5: "page_up", 6: "page_down", 7: "home", 8: "end",
    15: "f5", 17: "f6", 18: "f7", 19: "f8", 20: "f9", 21: "f10", 23: "f11", 24: "f12"};
const RV_KEY_FINAL = {A: "up", B: "down", C: "right", D: "left", H: "home", F: "end", P: "f1", Q: "f2", R: "f3", S: "f4"};

function rv_key_escape() {
    const c = rv_key_byte(true);
    if (c < 0 || c === 27) return "escape";
    if (c !== 91 && c !== 79) return c >= 32 && c < 127 ? "alt-" + String.fromCharCode(c) : "escape";
    const numbers = [0, 0];
    let count = 0, final = -1;
    for (let i = 0; i < 16; i++) {
        const b = rv_key_byte(true);
        if (b < 0) break;
        if (b >= 48 && b <= 57) {
            if (count === 0) count = 1;
            numbers[count - 1] = numbers[count - 1] * 10 + (b - 48);
        } else if (b === 59) {
            if (count === 0) count = 1;
            if (count < 2) count++;
        } else {
            final = b;
            break;
        }
    }
    const modifier = count === 2 ? numbers[1] : 1;
    const mods = {2: "shift-", 3: "alt-", 5: "ctrl-", 6: "ctrl-shift-"}[modifier] || "";
    const f = final < 0 ? "" : String.fromCharCode(final);
    if (f === "Z") return "shift-tab";
    if (RV_KEY_FINAL[f]) return mods + RV_KEY_FINAL[f];
    if (f === "~" && RV_KEY_TILDE[numbers[0]]) return mods + RV_KEY_TILDE[numbers[0]];
    return "unknown";
}

function rv_system_read_key(w) {
    rv_system_needs_node("system.read_key", w);
    rv_flush();
    rv_keys_begin();
    const c = rv_key_byte(false);
    if (c < 0) {
        rv_input_has_ended = true;
        return null;
    }
    if (c === 13 || c === 10) return "enter";
    if (c === 9) return "tab";
    if (c === 127 || c === 8) return "backspace";
    if (c === 27) return rv_key_escape();
    if (c === 0) return "ctrl-space";
    if (c < 27) return "ctrl-" + String.fromCharCode(96 + c);
    if (c < 32) return "unknown";
    const more = (c & 0xe0) === 0xc0 ? 1 : (c & 0xf0) === 0xe0 ? 2 : (c & 0xf8) === 0xf0 ? 3 : 0;
    const bytes = [c];
    for (let i = 0; i < more; i++) {
        const b = rv_key_byte(false);
        if (b < 0) break;
        bytes.push(b);
    }
    return Buffer.from(bytes).toString("utf8");
}

// ------------------------------------------------------------ json

function rv_json_parse(text, w) {
    if (typeof text !== "string") rv_stop(w, null, `json.parse needs text, but got ${rv_type_name(text)}.`);
    const s = text;
    let at = text[0] === "\uFEFF" ? 1 : 0, // the mark some Windows programs start a file with
        depth = 0;
    const stop = (what, say_found) => {
        let line = 1,
            column = 1;
        for (let i = 0; i < at; i++) {
            if (s[i] === "\n") {
                line++;
                column = 1;
            } else column++;
        }
        const found = at >= s.length ? "the end of the text" : s.charCodeAt(at) < 32 ? "a control character" : `"${s[at]}"`;
        if (!say_found) rv_stop(w, null, `json.parse: ${what}, at line ${line}, column ${column}.`);
        rv_stop(w, null, `json.parse: ${what}, but found ${found} at line ${line}, column ${column}.`);
    };
    const fail = (what) => stop(what, true);
    const space = () => {
        while (at < s.length && (s[at] === " " || s[at] === "\t" || s[at] === "\n" || s[at] === "\r")) at++;
    };
    const word = (wd) => {
        if (s.startsWith(wd, at)) {
            at += wd.length;
            return true;
        }
        return false;
    };
    const hex4 = () => {
        let v = 0;
        for (let i = 0; i < 4; i++) {
            if (at >= s.length) fail("expected 4 hex digits after \\u");
            const d = parseInt(s[at], 16);
            if (Number.isNaN(d)) fail("expected 4 hex digits after \\u");
            v = v * 16 + d;
            at++;
        }
        return v;
    };
    const string = () => {
        at++;
        let out = "";
        for (;;) {
            if (at >= s.length) fail("expected a closing quote");
            const c = s[at];
            if (c === '"') {
                at++;
                break;
            }
            if (s.charCodeAt(at) < 32) fail("text in JSON can't hold a raw control character (write it like \\n)");
            if (c !== "\\") {
                out += c;
                at++;
                continue;
            }
            at++;
            if (at >= s.length) fail("expected a character after \\");
            const e = s[at++];
            const simple = { '"': '"', "\\": "\\", "/": "/", b: "\b", f: "\f", n: "\n", r: "\r", t: "\t" };
            if (e in simple) out += simple[e];
            else if (e === "u") {
                let code = hex4();
                if (code >= 0xd800 && code <= 0xdbff && s.length - at >= 6 && s[at] === "\\" && s[at + 1] === "u") {
                    at += 2;
                    const low = hex4();
                    if (low >= 0xdc00 && low <= 0xdfff) code = 0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00);
                    else {
                        out += "�";
                        code = low;
                    }
                }
                if (code >= 0xd800 && code <= 0xdfff) code = 0xfffd;
                out += String.fromCodePoint(code);
            } else {
                at--;
                fail('expected one of \\" \\\\ \\/ \\b \\f \\n \\r \\t \\u after \\');
            }
        }
        return out;
    };
    const digit = () => at < s.length && s[at] >= "0" && s[at] <= "9";
    const number = () => {
        const from = at;
        let whole = true;
        if (s[at] === "-") at++;
        if (!digit()) fail("expected a digit");
        if (s[at] === "0") at++;
        else while (digit()) at++;
        if (s[at] === ".") {
            whole = false;
            at++;
            if (!digit()) fail("expected a digit after the .");
            while (digit()) at++;
        }
        if (s[at] === "e" || s[at] === "E") {
            whole = false;
            at++;
            if (s[at] === "+" || s[at] === "-") at++;
            if (!digit()) fail("expected a digit in the exponent");
            while (digit()) at++;
        }
        const t = s.slice(from, at);
        if (whole && t.length < 64) {
            const v = BigInt(t);
            if (v <= RV_MAX && v >= RV_MIN) return rv_whole(v, RV_NOWHERE);
        }
        const d = Number(t);
        if (!Number.isFinite(d)) {
            at = from;
            stop("this number is too big for Rove (the most is about 1.8e308)", false);
        }
        if (whole && !rv_digits_kept(t, d)) {
            at = from;
            stop("this number has more digits than a number can hold exactly (send it as text, in quotes)", false);
        }
        return rv_dec(d);
    };
    const value = () => {
        space();
        if (at >= s.length) fail("expected a value");
        if (++depth > 1000) fail("this JSON is nested too deeply (more than 1000 levels)");
        let v;
        const c = s[at];
        if (c === "{") {
            at++;
            v = new RvDict([]);
            space();
            if (s[at] === "}") at++;
            else
                for (;;) {
                    space();
                    if (s[at] !== '"') fail("expected a key in quotes");
                    const key = string();
                    space();
                    if (s[at] !== ":") fail("expected : after the key");
                    at++;
                    rv_dict_put(v, key, value());
                    space();
                    if (s[at] === ",") {
                        at++;
                        continue;
                    }
                    if (s[at] === "}") {
                        at++;
                        break;
                    }
                    fail("expected , or } in an object");
                }
        } else if (c === "[") {
            at++;
            const items = [];
            space();
            if (s[at] === "]") at++;
            else
                for (;;) {
                    items.push(value());
                    space();
                    if (s[at] === ",") {
                        at++;
                        continue;
                    }
                    if (s[at] === "]") {
                        at++;
                        break;
                    }
                    fail("expected , or ] in a list");
                }
            v = new RvList(items);
        } else if (c === '"') v = string();
        else if (c === "-" || (c >= "0" && c <= "9")) v = number();
        else if (word("true")) v = true;
        else if (word("false")) v = false;
        else if (word("null")) v = null;
        else fail("expected a value (an object, list, text, number, true, false or null)");
        depth--;
        return v;
    };
    const v = value();
    space();
    if (at < s.length) fail("expected the end after the value");
    return v;
}

function rv_json_quote(s) {
    let out = '"';
    for (const ch of s) {
        const c = ch.charCodeAt(0);
        if (ch === '"') out += '\\"';
        else if (ch === "\\") out += "\\\\";
        else if (ch === "\n") out += "\\n";
        else if (ch === "\r") out += "\\r";
        else if (ch === "\t") out += "\\t";
        else if (c < 32 || c === 127) out += "\\u" + c.toString(16).padStart(4, "0");
        else out += ch;
    }
    return out + '"';
}

function rv_json_write(parts, v, indent, depth, w) {
    if (depth > 1000) rv_stop(w, null, "json.text can't write this: it holds itself, or is nested more than 1000 levels.");
    const newline = (d) => {
        if (indent) parts.push("\n" + " ".repeat(indent * d));
    };
    if (v === null) parts.push("null");
    else if (typeof v === "boolean") parts.push(v ? "true" : "false");
    else if (typeof v === "bigint") parts.push(v.toString());
    else if (typeof v === "number" || v instanceof RvDec) {
        const d = rv_as_double(v);
        if (!Number.isFinite(d)) rv_stop(w, null, `json.text can't write ${rv_brief(v)}: JSON has no such number.`);
        parts.push(d !== Math.floor(d) ? rv_format_g(d, rv_shortest_precision(d)) : rv_show_number(v));
    } else if (typeof v === "string") parts.push(rv_json_quote(v));
    else if (v instanceof RvList) {
        parts.push("[");
        v.items.forEach((item, i) => {
            if (i) parts.push(",");
            newline(depth + 1);
            rv_json_write(parts, item, indent, depth + 1, w);
        });
        if (v.items.length) newline(depth);
        parts.push("]");
    } else if (v instanceof RvDict) {
        parts.push("{");
        let i = 0;
        for (const [key, value] of v.pairs()) {
            if (typeof key !== "string")
                rv_stop(w, 'JSON keys are text: use text keys, like {"1": ...}', `json.text can't write the key ${rv_brief(key)}.`);
            if (i++) parts.push(",");
            newline(depth + 1);
            parts.push(rv_json_quote(key), indent ? ": " : ":");
            rv_json_write(parts, value, indent, depth + 1, w);
        }
        if (v.size) newline(depth);
        parts.push("}");
    } else if (v instanceof RvRecord) {
        const t = v.type;
        parts.push("{");
        t.fields.forEach((name, i) => {
            if (i) parts.push(",");
            newline(depth + 1);
            parts.push(rv_json_quote(name), indent ? ": " : ":");
            rv_json_write(parts, v.fields[i], indent, depth + 1, w);
        });
        if (t.fields.length) newline(depth);
        parts.push("}");
    } else rv_stop(w, null, `json.text can't write ${rv_type_name(v)}.`);
}

function rv_json_text(v, w) {
    const parts = [];
    rv_json_write(parts, v, 0, 0, w);
    return parts.join("");
}

function rv_json_pretty(v, w) {
    const parts = [];
    rv_json_write(parts, v, 2, 0, w);
    return parts.join("");
}

// ------------------------------------------------------------ net
//
// Network connections need the C build: JavaScript in a page can't open them.

function rv_net_missing(name) {
    return (...args) => rv_stop(args[args.length - 1], "run it with rove run, not as JavaScript; a web page reaches servers through the js library (fetch).", `net.${name} doesn't work in JavaScript.`);
}
const rv_net_listen = rv_net_missing("listen");
const rv_net_accept = rv_net_missing("accept");
const rv_net_connect = rv_net_missing("connect");
const rv_net_send = rv_net_missing("send");
const rv_net_receive = rv_net_missing("receive");
const rv_net_send_file = rv_net_missing("send_file");
const rv_net_ready = rv_net_missing("ready");
const rv_net_run = rv_net_missing("run");
const rv_net_outcome = rv_net_missing("outcome");
const rv_net_ask = () => null; // http then starts the curl program
const rv_net_close = rv_net_missing("close");
const rv_net_port = rv_net_missing("port");
// This one needs no connection.
function rv_net_byte_size(text, w) {
    if (typeof text !== "string") rv_stop(w, null, `net.byte_size needs text, but got ${rv_type_name(text)}.`);
    return rv_byte_length(text);
}
const rv_net_peer = rv_net_missing("peer");
const rv_net_websocket = rv_net_missing("websocket");
const rv_net_send_message = rv_net_missing("send_message");
const rv_net_receive_message = rv_net_missing("receive_message");

// ------------------------------------------------------------ c fn, in JavaScript
//
// `use c "draw.h" <web: "draw.js">`: a program that runs as JavaScript calls
// the functions of draw.js where C would be called. Values are checked as
// rove.c checks them for C.

const RV_C_WHOLES = {
    int: [-2147483648n, 2147483647n],
    long: [-(2n ** 63n), 2n ** 63n - 1n],
    int64: [-(2n ** 63n), 2n ** 63n - 1n],
    uint: [0n, 4294967295n],
    uint8: [0n, 255n],
};

function rv_c_whole(v, type, what, w) {
    const n = v === (v | 0) ? v : rv_whole_or_undefined(v);
    if (n === undefined) rv_stop(w, null, `${what} is a C ${type}, which needs a whole number, but got ${rv_brief(v)}.`);
    const [low, high] = RV_C_WHOLES[type];
    if (n < low || n > high) rv_stop(w, null, `${what} is a C ${type}, which holds ${low} to ${high}, but got ${n}.`);
    return Number(n);
}

function rv_c_double(v, what, w) {
    if (typeof v === "number") return v;
    if (!rv_is_number(v)) rv_stop(w, null, `${what} needs a number, but got ${rv_brief(v)}.`);
    return rv_as_double(v);
}

function rv_c_bool(v, what, w) {
    if (typeof v !== "boolean") rv_stop(w, null, `${what} needs true or false, but got ${rv_brief(v)}.`);
    return v;
}

function rv_c_text(v, what, w) {
    if (typeof v !== "string") rv_stop(w, null, `${what} needs text, but got ${rv_brief(v)}.`);
    return v;
}

const rv_from_js_text = (v) => (v === null || v === undefined ? null : String(v));

// ------------------------------------------------------------ js: the browser
//
// The page (rove-web.js) and the program talk the way the WebAssembly
// build does: values cross as JSON, with {"$fn": n} for a Rove function,
// {"$js": n} for something of JavaScript's, {"$ok": v} and {"$err": v} for
// results, and "$type" for a record. So the page and the packages built on
// it (page, wire) work the same for both builds.

let rv_host = null; // set by the page: { request(json) -> [failed, text] }
let rv_web_functions = [];
let rv_web_free_ids = [];

function rv_web_keep(f) {
    if (rv_web_free_ids.length) {
        const id = rv_web_free_ids.pop();
        rv_web_functions[id] = f;
        return id;
    }
    rv_web_functions.push(f);
    return rv_web_functions.length - 1;
}

function rv_web_release(id) {
    if (id < 0 || id >= rv_web_functions.length || rv_web_functions[id] === null) return;
    rv_web_functions[id] = null;
    rv_web_free_ids.push(id);
}

function rv_web_write(parts, v, depth, w) {
    if (depth > 1000) rv_stop(w, null, "this value holds itself, or is nested more than 1000 levels, so it can't go to the page.");
    if (v === null || v === undefined) parts.push("null");
    else if (typeof v === "boolean") parts.push(v ? "true" : "false");
    else if (typeof v === "bigint") parts.push(v.toString());
    else if (typeof v === "number" || v instanceof RvDec) {
        if (!Number.isFinite(rv_as_double(v))) parts.push("null");
        else rv_json_write(parts, v, 0, 0, w);
    } else if (typeof v === "string") parts.push(rv_json_quote(v));
    else if (v instanceof RvList) {
        parts.push("[");
        v.items.forEach((item, i) => {
            if (i) parts.push(",");
            rv_web_write(parts, item, depth + 1, w);
        });
        parts.push("]");
    } else if (v instanceof RvDict) {
        parts.push("{");
        let i = 0;
        for (const [key, value] of v.pairs()) {
            if (i++) parts.push(",");
            parts.push(rv_json_quote(typeof key === "string" ? key : rv_to_text(key)), ":");
            rv_web_write(parts, value, depth + 1, w);
        }
        parts.push("}");
    } else if (v instanceof RvRecord) {
        parts.push('{"$type":', rv_json_quote(v.type.name));
        v.type.fields.forEach((name, i) => {
            parts.push(",", rv_json_quote(name), ":");
            rv_web_write(parts, v.fields[i], depth + 1, w);
        });
        parts.push("}");
    } else if (v instanceof RvResult) {
        parts.push(v.ok ? '{"$ok":' : '{"$err":');
        rv_web_write(parts, v.value, depth + 1, w);
        parts.push("}");
    } else if (v instanceof RvFunc) {
        parts.push(rv_host ? `{"$fn":${rv_web_keep(v)}}` : "null");
    } else parts.push("null");
}

function rv_web_unmark(v) {
    if (v instanceof RvList) {
        for (let i = 0; i < v.items.length; i++) v.items[i] = rv_web_unmark(v.items[i]);
        return v;
    }
    if (!(v instanceof RvDict)) return v;
    if (v.size === 1) {
        const [[key, value]] = v.pairs();
        if (key === "$ok") return rv_ok(rv_web_unmark(value));
        if (key === "$err") return rv_err(rv_web_unmark(value));
        if (key === "$fn" && typeof value === "number" && Number.isInteger(value)) {
            const f = rv_web_functions[Number(value)];
            if (f) return f;
        }
    }
    v.change(rv_web_unmark);
    return rv_web_record(v);
}

// A dictionary marked {"$type": "Todo", ...} as the record it stands for,
// when its fields are exactly that type's and each fits its kind. Anything
// else stays the dictionary it is.
function rv_web_record(d) {
    const mark = d.get("$type");
    if (!mark || typeof mark !== "string") return d;
    const t = rv_types_by_name.get(mark);
    if (!t || d.size !== t.fields.length + 1) return d;
    const values = [];
    for (let i = 0; i < t.fields.length; i++) {
        const value = d.get(t.fields[i]);
        if (value === undefined || !rv_fits_kind(value, t.kinds[i])) return d;
        values.push(value);
    }
    return new RvRecord(t, values);
}

function rv_web_read(text, w) {
    if (text === "") return null;
    return rv_web_unmark(rv_json_parse(text, w));
}

function rv_web_ask(op, shown, a, b, c, w) {
    if (!rv_host)
        rv_stop(w, "build it for the web: rove build app.rv --web, or try it with rove web app.rv", `${shown} only works in a web browser.`);
    const parts = [`{"op":"${op}","a":`];
    rv_web_write(parts, a, 0, w);
    parts.push(',"b":');
    rv_web_write(parts, b, 0, w);
    parts.push(',"c":');
    rv_web_write(parts, c, 0, w);
    parts.push("}");
    rv_flush();
    const [failed, answer] = rv_host.request(parts.join(""));
    if (failed) rv_stop(w, null, `${shown}: ${answer}`);
    return rv_web_read(answer, w);
}

const rv_js_call = (path, args, w) => rv_web_ask("call", "js.call", path, args, null, w);
const rv_js_method = (object, name, args, w) => rv_web_ask("method", "js.method", object, name, args, w);
const rv_js_get = (path, w) => rv_web_ask("get", "js.get", path, null, null, w);
const rv_js_set = (path, value, w) => rv_web_ask("set", "js.set", path, value, null, w);
const rv_js_new = (path, args, w) => rv_web_ask("new", "js.new", path, args, null, w);
const rv_js_run = (code, values, w) => rv_web_ask("run", "js.run", code, values, null, w);
function rv_js_load(name, then, w) {
    if (!(then instanceof RvFunc)) rv_stop(w, null, `js.load needs a function to call once it's loaded, but got ${rv_type_name(then)}.`);
    return rv_web_ask("load", "js.load", name, then, null, w);
}
const rv_js_free = (object, w) => rv_web_ask("free", "js.free", object, null, null, w);
const rv_js_in_browser = (w) => rv_host !== null;

// ------------------------------------------------------------ startup

// Run some Rove code: the program's top-level code, or a function the page
// calls. A stop prints its report; system.exit ends the program.
// Gives back the exit code: 0, 1 after a stop, or system.exit's.
let rv_exited = false;
function rv_guard(body) {
    try {
        body();
        rv_tasks_end(0);
        return 0;
    } catch (e) {
        if (e instanceof RvExit) {
            rv_flush();
            rv_exited = true;
            return e.code;
        }
        if (e instanceof RvPassUp) e = new RvStop("? passed a value up outside any function.", RV_NOWHERE, null);
        if (rv_out_of_memory_error(e)) {
            // As in C, running out of memory ends the program: attempt and
            // test blocks don't catch it.
            rv_report("Stopped", RV_NOWHERE, "the computer ran out of memory.", null, null);
            return 1;
        }
        const stop = rv_as_stop(e);
        if (!stop) throw e;
        rv_report("Stopped", stop.w, stop.message, null, stop.fix);
        return 1;
    } finally {
        rv_flush();
    }
}

// The program's files, for reports: [[name, source], ...]
function rv_setup(files, args) {
    rv_files = files.map(([name, source]) => ({ name, lines: source.split("\n") }));
    rv_args = args || [];
    const env = typeof process !== "undefined" && process.env ? process.env : {};
    if (env.ROVE_TESTING) {
        rv_testing = true;
        rv_test_only = env.ROVE_TEST_ONLY || null;
        rv_proved = (env.ROVE_PROVED || "").split("\n");
        rv_examples = (env.ROVE_EXAMPLES || "").split("\n");
    }
}

// Under node: run the program, then end with its exit code. The program
// runs on a thread with a big stack, so deep recursion goes as deep as C's.
function rv_main(files, program) {
    const threads = require("worker_threads");
    if (threads.isMainThread && !process.env.ROVE_JS_NO_THREAD) {
        const worker = new threads.Worker(__filename, {
            argv: process.argv.slice(2),
            workerData: "rove",
            resourceLimits: { stackSizeMb: 900 },
            stdout: false,
            stderr: false,
            stdin: false,
        });
        // The few things only the main thread may do, asked for by
        // rv_ask_main: change folder, and what Ctrl-C does.
        let ignoring = 0;
        const no_interrupt = () => {};
        worker.on("message", (m) => {
            if (!m || !m.rove_ask) return;
            const answer = new Int32Array(m.answer);
            let result = 0;
            if (m.rove_ask === "chdir") {
                try {
                    process.chdir(m.path);
                } catch (e) {
                    result = e.code === "ENOENT" ? 1 : e.code === "ENOTDIR" ? 2 : 3;
                }
            } else if (m.rove_ask === "interrupts") {
                // A count, so a pipeline inside ignore_interrupts(true) leaves it on.
                ignoring += m.on ? 1 : -1;
                if (ignoring === 1 && m.on) process.on("SIGINT", no_interrupt);
                if (ignoring === 0) process.removeListener("SIGINT", no_interrupt);
            }
            Atomics.store(answer, 0, result + 1);
            Atomics.notify(answer, 0);
        });
        worker.on("exit", (code) => process.exit(code));
        worker.on("error", (e) => {
            if (e && e.code === "ERR_WORKER_OUT_OF_MEMORY") {
                console.error("Stopped: the computer ran out of memory.");
                process.exit(1);
            }
            console.error(e);
            process.exit(70);
        });
        return;
    }
    rv_setup(files, process.argv.slice(2));
    let code = rv_guard(program);
    if (code === 0 && rv_testing && !rv_exited) {
        rv_test_print(`#rove-tests ${rv_tests_passed} ${rv_tests_failed}\n`);
        code = rv_tests_failed ? 1 : 0;
    }
    rv_flush();
    if (env_has("ROVE_TIME")) rv_print_times();
    process.exit(code);
}

function env_has(name) {
    return typeof process !== "undefined" && process.env && !!process.env[name];
}

// In a web page: the page gives its host, then starts the program, then
// calls Rove functions as things happen.
function rv_web_start(files, program, host) {
    rv_host = host;
    rv_page_out = (text) => host.write(1, text);
    rv_page_err = (text) => host.write(2, text);
    // input() asks the host for a line, when it has a way (a playground's
    // answers box); otherwise it gets "".
    if (host.input) rv_input_line = () => text_or_empty(host.input());
    rv_setup(files, []);
    return rv_web_enter(program);
}

function text_or_empty(v) {
    return typeof v === "string" ? v : "";
}

function rv_web_enter(body) {
    rv_depth = 0;
    rv_calls.length = 0;
    rv_library_calls.length = 0;
    rv_section_stack.length = 0;
    const code = rv_guard(body);
    if (rv_exited) rv_host.exited(code);
    else if (code !== 0) rv_host.stopped(code);
    return code;
}

// The page calls function number `id` with a JSON list of values, and
// gets back JSON, or undefined if it stopped. A function that takes fewer values gets the first ones.
function rv_web_call(id, json) {
    const f = rv_web_functions[id];
    let reply; // undefined if it stopped
    rv_web_enter(() => {
        if (!(f instanceof RvFunc)) return;
        const got = rv_web_apply(f, json);
        const parts = [];
        rv_web_write(parts, got, 0, RV_NOWHERE);
        reply = parts.join("");
    });
    return reply;
}

function rv_web_apply(f, json) {
    const args = rv_web_read(json, RV_NOWHERE);
    let values = args instanceof RvList ? args.items : [];
    if (f.nparams >= 0 && values.length > f.nparams) values = values.slice(0, f.nparams);
    return rv_call(f, values, RV_NOWHERE);
}

// What a page's view function gives back, as the pieces rove-web.js draws:
// text, or {tag, attrs, on, kids, key, html}. The same as turning it into
// JSON and reading that, without the JSON. A function in `on` stays the
// Rove function; rv_web_hear calls it.
//
// `drawn` is what it gave back last time. A piece with a key that says the
// same as the one drawn for it is that very piece again, so rove-web.js
// passes it by without looking inside: in a long list, that's nearly all.
function rv_web_view(id, drawn) {
    const f = rv_web_functions[id];
    let pieces;
    rv_web_enter(() => {
        const found = [];
        if (f instanceof RvFunc) {
            const got = rv_call(f, [], RV_NOWHERE);
            rv_web_next_drawn = 0;
            rv_web_pieces(found, got, 0, drawn || rv_web_no_pieces);
        }
        pieces = found;
    });
    return pieces;
}

const rv_web_no_pieces = Object.freeze([]);

// How far along the pieces drawn before we are, in the place whose pieces
// are being made now: the ones before this were passed or used.
let rv_web_next_drawn = 0;

// The piece drawn before with this key. In between, a few may be gone.
function rv_web_drawn_for(drawn, tag, key) {
    const end = Math.min(drawn.length, rv_web_next_drawn + 4);
    for (let i = rv_web_next_drawn; i < end; i++) {
        if (drawn[i].key === key && drawn[i].tag === tag) {
            rv_web_next_drawn = i + 1;
            return drawn[i];
        }
    }
    return null;
}

// Does this say the same as a piece that's drawn? It may say no when
// that's quicker than being sure. What to call is new at every draw, so
// the drawn piece gets that on the way; the page looks there.
function rv_web_same(v, was) {
    if (typeof was === "string") {
        if (typeof v === "string") return v === was;
        return (typeof v === "number" || v === true) && rv_web_words(v) === was;
    }
    if (!(v instanceof RvDict) || was.el === null || was.html !== null) return false;
    const few = v.few;
    if (few === null || few.length !== 10 || few[0] !== "tag" || few[2] !== "attrs" || few[4] !== "on" || few[6] !== "kids" || few[8] !== "key") return false;
    if (few[1] !== was.tag || few[9] !== was.key) return false;
    const attrs = few[3];
    const on = few[5];
    const inside = few[7];
    if (!(attrs instanceof RvDict) || !(on instanceof RvDict) || !(inside instanceof RvList)) return false;
    const says = attrs.few;
    if (says === null || says.length !== 2 * rv_web_count(was.attrs)) return false;
    for (let i = 0; i < says.length; i += 2) {
        const name = says[i];
        // A box follows what a person does with it, so the page has to look
        // at it every time.
        if (name === "value" || name === "checked" || name === "selected" || name === "disabled" || name === "indeterminate") return false;
        if (says[i + 1] !== was.attrs[name]) return false;
    }
    const kids = inside.items;
    if (kids.length !== was.kids.length) return false;
    const hears = on.few;
    if (hears === null || hears.length !== 2 * rv_web_count(was.on)) return false;
    for (let i = 0; i < hears.length; i += 2) {
        const heard = was.on[hears[i]];
        if (!heard || !(hears[i + 1] instanceof RvFunc)) return false;
        heard.rove = hears[i + 1];
    }
    for (let i = 0; i < kids.length; i++) if (!rv_web_same(kids[i], was.kids[i])) return false;
    return true;
}

function rv_web_pieces(out, v, depth, drawn) {
    if (typeof v === "string") {
        out.push(v);
        return;
    }
    if (v === null || v === undefined || v === false) return;
    if (depth > 1000) rv_stop(RV_NOWHERE, null, "this value holds itself, or is nested more than 1000 levels, so it can't go to the page.");
    if (v instanceof RvDict) {
        // Long lists come through here at every draw, so this looks each
        // part up once and makes nothing it doesn't keep.
        const few = v.few;
        const usual = few !== null && few[0] === "tag" && few[2] === "attrs" && few[4] === "on" && few[6] === "kids" && few[8] === "key";
        const tag = usual ? few[1] : v.get("tag");
        const on = usual ? few[5] : v.get("on");
        const inside = usual ? few[7] : v.get("kids");
        // All three, as page.element makes them. Data that has fewer isn't a
        // piece, and rove-web.js keeps data from having all three.
        if (typeof tag === "string" && tag !== "" && on instanceof RvDict && inside instanceof RvList) {
            const key = usual ? few[9] : v.get("key");
            const html = usual && few.length === 10 ? undefined : v.get("html");
            let was = null;
            if (typeof key === "string") {
                was = rv_web_drawn_for(drawn, tag, key);
                if (was !== null && rv_web_same(v, was)) {
                    out.push(was);
                    return;
                }
            } else if (out.length < drawn.length) {
                was = drawn[out.length];
                if (was.tag !== tag) was = null; // words have no tag
                rv_web_next_drawn = out.length + 1;
            }
            const kids = [];
            const next = rv_web_next_drawn;
            rv_web_next_drawn = 0;
            const before = was !== null ? was.kids : rv_web_no_pieces;
            for (const kid of inside.items) rv_web_pieces(kids, kid, depth + 1, before);
            rv_web_next_drawn = next;
            out.push({
                tag,
                attrs: rv_web_named(usual ? few[3] : v.get("attrs"), rv_web_plain),
                on: rv_web_named(on, rv_web_handler),
                key: key === undefined ? null : rv_web_plain(key),
                kids,
                html: html === undefined ? null : rv_web_plain(html),
                el: null,
            });
            return;
        }
    } else if (v instanceof RvList) {
        for (const item of v.items) rv_web_pieces(out, item, depth + 1, drawn);
        return;
    } else if (v instanceof RvResult) {
        if (v.ok) rv_web_pieces(out, v.value, depth + 1, drawn);
        else out.push(rv_web_words(v.value));
        return;
    }
    out.push(rv_web_words(v));
}

const rv_web_nothing_named = Object.freeze({});

// How many names these have.
function rv_web_count(named) {
    if (named === rv_web_nothing_named) return 0;
    let count = 0;
    for (const _ in named) count++;
    return count;
}

function rv_web_named(d, change) {
    if (!(d instanceof RvDict) || d.size === 0) return rv_web_nothing_named;
    const named = {};
    const parts = d.flat();
    for (let i = 0; i < parts.length; i += 2) {
        const name = parts[i];
        named[typeof name === "string" ? name : rv_to_text(name)] = change(parts[i + 1]);
    }
    return named;
}

const rv_web_handler = (v) => (v instanceof RvFunc ? { rove: v } : null);

// A value as plain JavaScript.
function rv_web_plain(v) {
    if (v === null || typeof v === "string" || typeof v === "boolean") return v;
    if (typeof v === "number") return Number.isFinite(v) ? v : null;
    const parts = [];
    rv_web_write(parts, v, 0, RV_NOWHERE);
    return JSON.parse(parts.join(""));
}

// A value that isn't a piece, as the words the page shows for it.
function rv_web_words(v) {
    const plain = rv_web_plain(v);
    return plain !== null && typeof plain === "object" ? JSON.stringify(plain) : String(plain);
}

// Call a function a piece holds, with what happened as JSON. Gives back
// why it said no, if what it gave back is err(why).
function rv_web_hear(handler, json) {
    let refused;
    rv_web_enter(() => {
        const got = rv_web_apply(handler.rove, json);
        if (got instanceof RvResult && !got.ok) refused = rv_web_words(got.value);
    });
    return refused;
}

// The end of a test block that threw: a failed expect (already reported),
// or a stop, which fails the test.
function rv_test_caught(e) {
    if (e instanceof RvTestFail) return;
    const stop = rv_as_stop(e);
    if (!stop) throw e;
    try {
        rv_test_fail(`it stopped: ${stop.message}`, stop.w);
    } catch (f) {
        if (!(f instanceof RvTestFail)) throw f;
    }
}

// A call into a library remembers where it was made, so a report from
// inside the library can say.
function rv_in_library(w, f, args, settings) {
    rv_library_call(w);
    const r = f(args, settings);
    rv_library_return();
    return r;
}
