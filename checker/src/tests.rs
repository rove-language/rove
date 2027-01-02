use super::*;

/// Checked with every built-in library available to `use`, as `rove` does.
fn checked(source: &str) -> CheckResult<Checked> {
    let mut program = rove_reader::read(source).expect("test code should read");
    rove_reader::lower::lower(&mut program).expect("test code should lower");
    let imports =
        rove_library::catalog::MODULES.iter().map(|m| (m.name.to_string(), Import::Builtin(m))).collect();
    check_with(&program, &imports)
}

/// The report for the first mistake in `source`, from "Error:" on.
fn report(source: &str) -> String {
    let err = checked(source).expect_err("expected a mistake");
    err.report("test.rv", source)
}

fn ok(source: &str) {
    if let Err(err) = checked(source) {
        panic!("should check cleanly, but:\n{}", err.report("test.rv", source));
    }
}

#[test]
fn accepts_ordinary_programs() {
    ok("let x = 1\nvar y = x + 2\ny += 1\nprint(y)");
    ok("fn f(a, b = a) = a + b\nprint(f(1))");
    ok("fn later() = early()\nfn early() = 1\nprint(later())");
    ok("for i in 1...3:\n    if i == 2:\n        break\n    print(i)");
    ok("let xs = [3, 1, 2]\nprint(sort(xs) <order: high_first, by: fn(x) = -x>)");
    ok("fn key(x) = x\nprint(sort([1]) <by: key>)");
    ok("using sort <order: high_first>\nsort([1, 2])");
    ok("let avg = 2.5\nprint(\"{avg <digits: 1, width: 6, align: right>}\")");
}

#[test]
fn names_that_dont_exist() {
    let r = report("let fruits = [1]\nfor fruit in fruits:\n    print(frut)");
    assert!(r.starts_with("Error: I don't know anything called \"frut\"."), "{r}");
    assert!(r.contains("did you mean \"fruit\"?"), "{r}");
    assert!(report("print(zzz)").contains("Fix: create it first, like: let zzz = ..."));
}

#[test]
fn let_cannot_change() {
    let r = report("let lives = 3\nlives -= 1");
    assert!(r.starts_with("Error: \"lives\" was made with let, so it can't change."), "{r}");
}

#[test]
fn settings_typos() {
    let r = report("sort([1]) <order: hihg_first>");
    assert!(r.contains("\"hihg_first\" isn't an order that sort knows."), "{r}");
    assert!(r.contains("did you mean \"high_first\"?"), "{r}");
    assert!(r.contains("choices for order: low_first (default), high_first"), "{r}");

    let r =
        report("fn greet(name) <style: friendly | formal>:\n    print(name)\ngreet(\"Leo\") <mood: formal>");
    assert!(r.contains("greet doesn't have a setting called \"mood\"."), "{r}");
    assert!(r.contains("the settings greet has are: style"), "{r}");

    let r = report("using sort <methd: quick>");
    assert!(r.contains("sort doesn't have a setting called \"methd\"."), "{r}");
    assert!(r.contains("did you mean \"method\"?"), "{r}");

    assert!(report("print(average([1]) <digits: 1>)").contains("average doesn't have any settings."));
    assert!(report("join([\"a\"]) <with: 3>").contains("the with setting needs text"));
}

#[test]
fn settings_inside_a_function() {
    ok("fn f() <style: a | b>:\n    print(settings.style)");
    let r = report("fn f() <style: a | b>:\n    print(settings.stlye)");
    assert!(r.contains("f doesn't have a setting called \"stlye\"."), "{r}");
}

#[test]
fn sure_type_mistakes() {
    let r = report("let total = 42\nprint(\"Total: \" + total)");
    assert!(r.starts_with("Error: I can't add text and a number."), "{r}");
    assert!(report("print(1 / 0)").contains("I can't divide by zero."));
    assert!(report("print(\"a\" * 2)").contains("I can only multiply numbers, but got text and a number."));
    assert!(report("print(5.length)").contains("a number doesn't have anything called \".length\"."));
    assert!(report("let s = \"hi\"\ns.add(1)").contains("text doesn't have an action called \".add()\"."));
    let r = report("let xs = [1, 2]\nprint(xs.filter(fn(x) = x > 1))");
    assert!(r.contains("a list doesn't have an action called \".filter()\"."), "{r}");
    assert!(r.contains("Fix: filter isn't an action: it's a built-in, used like filter(list, function)"), "{r}");
}

#[test]
fn unsure_types_are_left_for_running() {
    ok("fn f(x) = x + 1\nprint(f(\"a\"))");
    ok("var x = 1\nx = \"now text\"\nprint(\"a\" + x)");
}

#[test]
fn wrong_number_of_values() {
    assert!(report("fn f(a) = a\nf(1, 2)").contains("f needs 1 value (a), but got 2."));
    assert!(report("fn f(a, b = 1) = a\nf()").contains("f needs 1 to 2 values (a, b), but got 0."));
    assert!(report("take([1])").contains("take needs 2 values (list, count), but got 1."));
}

#[test]
fn control_flow_in_the_wrong_place() {
    assert!(report("return 1").contains("return can only be used inside a function."));
    assert!(report("break").contains("break can only be used inside a loop."));
    assert!(report("fn f():\n    break").contains("break can only be used inside a loop."));
}

#[test]
fn records_what_calls_refer_to() {
    let info = checked("fn greet() <style: a | b>:\n    print(1)\ngreet()\nsort([1])").unwrap();
    assert_eq!(info.calls[&(3, 1)], Callee::User((1, 4)));
    assert!(matches!(info.calls[&(4, 1)], Callee::Builtin(b) if b.name == "sort"));
    assert_eq!(info.functions[&(1, 4)].settings[0].name, "style");
}

#[test]
fn settings_from_names() {
    ok("let sep = \" - \"\nprint(join([\"a\"]) <with: sep>)");
    ok("let places = 2\nprint(round(2.555) <digits: places>)");
    assert!(report("let n = 2\nprint(join([\"a\"]) <with: n>)").contains("the with setting needs text"));
    assert!(report("round(1.5) <digits: 2.5>").contains("needs a whole number that is 0 or more"));
    assert!(report("print(\"{1 <width: -3>}\")").contains("needs a whole number that is 0 or more"));
}

#[test]
fn using_a_function_that_doesnt_exist() {
    let r = report("using srot <order: high_first>");
    assert!(r.contains("I don't know a function called \"srot\"."), "{r}");
    assert!(r.contains("did you mean \"sort\"?"), "{r}");
}

#[test]
fn using_a_library_function() {
    ok("use time\nusing time.date <zone: \"UTC\">\nprint(time.date(0))");
    ok("use time\nusing time.date <zone: \"UTC\">:\n    print(time.date(0))");
    let r = report("using time.date <zone: \"UTC\">");
    assert!(r.contains("using time.date needs the library time, but it isn't brought in."), "{r}");
    assert!(r.contains("Fix: put `use time` at the top of the file."), "{r}");
    let r = report("use time\nusing time.dat <zone: \"UTC\">");
    assert!(r.contains("time doesn't have anything called \"dat\"."), "{r}");
    assert!(r.contains("did you mean \"date\"?"), "{r}");
    assert!(report("use time\nusing time.date <zon: \"UTC\">").contains("did you mean \"zone\"?"));
    assert!(report("use math\nusing math.pi <digits: 2>").contains("math.pi isn't a function"));
    assert!(report("let t = 1\nusing t.date <zone: \"UTC\">").contains("\"t\" isn't a library"));
}

#[test]
fn counts_values_for_functions_held_by_let() {
    assert!(report("let double = fn(x) = x * 2\ndouble(1, 2)").contains("double needs 1 value, but got 2."));
    assert!(
        report("print(filter([1], fn(a, b) = a))").contains("filter gives the function one item at a time")
    );
    assert!(report("print(sort([1]) <by: fn(a, b) = a>)").contains("sort gives the by function one item"));
    ok("var f = fn(x) = x\nf = fn(a, b) = a\nprint(f(1, 2))");
}

/// Check `source` with the library `lib` (written in Rove) available as `geo`,
/// and math built in.
fn with_lib(lib: &str, source: &str) -> CheckResult<Checked> {
    let lib_program = rove_reader::read(lib).expect("library should read");
    let mut imports = Imports::new();
    imports.insert("math".into(), Import::Builtin(rove_library::builtin_module("math").unwrap()));
    imports.insert("geo".into(), Import::Rove(interface(&lib_program, &check(&lib_program).expect("library should check"), 0, "geo")));
    let program = rove_reader::read(source).expect("test code should read");
    check_with(&program, &imports)
}

#[test]
fn libraries() {
    let lib = "let unit = 1\nfn area(r) = r * r\nfn label(x) <style: short | long = short>:\n    return x\n";
    assert!(with_lib(lib, "use geo\nuse math\nprint(geo.area(2), geo.unit, math.sqrt(4), math.pi)").is_ok());
    assert!(with_lib(lib, "use geo\nprint(geo.label(1) <style: long>)").is_ok());
    assert!(with_lib(lib, "use geo\nlet f = geo.area\nprint(f(3))").is_ok());

    let message = |source: &str| with_lib(lib, source).expect_err("expected a mistake").message;
    assert!(message("use geo\nprint(geo.aera(1))").contains("doesn't have anything called \"aera\""));
    assert!(message("use geo\nprint(geo.area(1, 2))").contains("area"));
    assert!(message("use geo\nprint(geo.label(1) <style: tall>)").contains("tall"));
    assert!(message("use math\nprint(math.sqroot(1))").contains("sqroot"));
    assert!(message("use nope\n").contains("can't find a library"));
    assert!(message("print(geo.area(1))").contains("geo"));
    assert!(message("if true:\n    use math\n").contains("top of the file"));
    assert!(message("print(1)\nuse math\n").contains("before any other code"));
    assert!(message("use geo\nuse geo\n").contains("already used, on line 1"));
    assert!(message("use geo\nlet geo = 1\n").contains("library used on line 1"));
}

#[test]
fn match_mistakes() {
    ok("fn f(v):\n    match v:\n        1 | 2 => print(1)\n        n if n > 2 => print(n)\n        [a, ...b] => print(a, b)\n        _ => print(0)");
    assert!(report("match 1:\n    _ => print(1)\n    2 => print(2)").contains("can never be reached"));
    assert!(report("match 1:\n    1 => print(1)\n    1 => print(2)").contains("already a case, on line 2"));
    assert!(report("match \"x\":\n    5 => print(1)").contains("can never fit"));
    assert!(report("match [1]:\n    [a, a] => print(a)").contains("used twice"));
    assert!(report("match 1:\n    a => print(1)\nprint(a)").contains("\"a\""));
}

#[test]
fn type_mistakes() {
    let t = "type P:\n    name: text\n    score: number = 0\n";
    ok(&format!("{t}var p = P(name: \"a\")\np.score += 1\nprint(p.name, P(\"b\", 2))"));
    assert!(report(&format!("{t}let p = P()")).contains("needs name"));
    assert!(report(&format!("{t}let p = P(nme: \"a\")")).contains("did you mean \"name\""));
    assert!(report(&format!("{t}let p = P(name: 5)")).contains("should be text"));
    assert!(report(&format!("{t}let p = P(name: \"a\")\nprint(p.scroe)")).contains("did you mean \"score\""));
    assert!(report(&format!("{t}let p = P(name: \"a\")\np.score = 1")).contains("made with let"));
    assert!(report(&format!("{t}let p = P(\"a\", 1, 2)")).contains("has 2 field(s)"));
    assert!(report(&format!("{t}let x = P")).contains("is a type"));
    assert!(report(&format!("{t}print(sum(x: 1))")).contains("only types and functions made with fn take values by name"));
    assert!(report("type Q:\n    pos: Pnt\n").contains("kind \"Pnt\""));
    assert!(report(&format!("{t}match 1:\n    Q(x: 1) => print(1)")).contains("type called \"Q\""));
    assert!(report(&format!("{t}match P(name: \"a\"):\n    P(nme: n) => print(n)"))
        .contains("field called \"nme\""));
    assert!(report("let limit = 5\nmatch 7:\n    limit => print(1)").contains("already means something"));
    assert!(report("match 7:\n    5...1 => print(1)").contains("low number to the high"));
    assert!(report("match \"b\":\n    \"a\"...\"z\" => print(1)").contains("only works with numbers"));
    assert!(report("match true:\n    true => print(1)\n    false => print(2)\n    _ => print(3)")
        .contains("never be reached"));
}

#[test]
fn test_block_mistakes() {
    ok("fn add(a, b) = a + b\ntest \"adds\":\n    expect add(1, 2) == 3");
    assert!(report("expect 1 == 1").contains("goes inside a test"));
    assert!(report("fn f():\n    test \"x\":\n        expect true").contains("not inside a function"));
    assert!(report("test \"x\":\n    expect true\n    return 1").contains("can't be used inside a test"));
    assert!(report("test \"x\":\n    test \"y\":\n        expect true").contains("inside another test"));
}

#[test]
fn failures_nobody_looks_at() {
    let save = "fn save(x):\n    if x == 1:\n        return err(\"no\")\n    return ok(x)\n";
    let with = |rest: &str| format!("{save}{rest}");
    assert!(report(&with("save(2)")).contains("save can fail, but nothing looks at whether it worked."));
    assert!(report(&with("let kept = save(2)\nprint(1)")).contains("kept holds whether save worked"));
    // Failing passes from function to function, by `?`, by return or by a name.
    for body in ["return ok(save(x)?)", "return save(x)", "let r = save(x)\n    return r"] {
        assert!(report(&with(&format!("fn outer(x):\n    {body}\nouter(2)"))).contains("outer can fail"), "{body}");
    }
    assert!(report("fn f():\n    err(\"no\")\nf()").contains("err(...) on its own does nothing"));
    assert!(report("attempt(fn() = 1)").contains("attempt can fail"));
    ok(&with("let _ = save(1)\nlet _ = save(2)"));
    ok(&with("match save(2):\n    ok(x) => print(x)\n    err(why) => print(why)"));
    ok(&with("fn quiet(x):\n    let r = save(x)\n    print(r)\nquiet(1)"));
    // A function that also promises something can fail all the same.
    let promising = "fn f(x):\n    promises result > 0\n    if x == 1:\n        return err(\"no\")\n    return ok(x)\n";
    assert!(report(&format!("{promising}f(2)")).contains("f can fail"));
    ok("fn f(x):\n    promises result > 0\n    return x\nf(2)");
    // A function inside that can fail doesn't make the outer one fail.
    ok(&with("fn outer():\n    fn inner(x) = save(x)\n    print(inner(1))\nouter()"));
}

#[test]
fn a_test_has_to_check_something() {
    assert!(report("test \"x\":\n    print(1)").contains("this test never checks anything"));
    ok("test \"x\":\n    for i in 1...3:\n        expect i > 0");
}

#[test]
fn every_mistake_at_once() {
    let mut program = rove_reader::read("print(one)\nlet x = two + 1\nprint(x + three)\nprint(one)").unwrap();
    rove_reader::lower::lower(&mut program).unwrap();
    let found = check_all(&program, &Default::default(), false).unwrap_err();
    let names: Vec<_> = found.iter().map(|m| (m.span.unwrap().line, m.message.clone())).collect();
    assert_eq!(names.len(), 3, "{names:?}");
    assert_eq!(names.iter().map(|n| n.0).collect::<Vec<_>>(), [1, 2, 3]);
}

#[test]
fn values_never_used_are_only_noted() {
    let notes = |source: &str| {
        let mut program = rove_reader::read(source).unwrap();
        rove_reader::lower::lower(&mut program).unwrap();
        let checked = check_all(&program, &Default::default(), false).unwrap();
        checked.notes.iter().map(|n| n.message.clone()).collect::<Vec<_>>()
    };
    assert_eq!(notes("let a = 1\nprint(2)"), ["a is made here, but nothing uses it."]);
    assert_eq!(notes("fn f(a, b) = a\nprint(f(1, 2))"), ["f is given b, but never uses it."]);
    // Given to other code, a function takes what that code gives it.
    assert!(notes("fn f(a) = 1\nprint(map([1], f))").is_empty());
    assert!(notes("let _a = 1\nprint(2)").is_empty());
    // A file that only makes things is for others to use.
    assert!(notes("let a = 1\nfn f() = 2").is_empty());
}

#[test]
fn calling_c() {
    ok("use c \"math.h\" <link: m>\nc fn cos(x: double) -> double\nprint(cos(0) + 1)");
    ok("c fn puts(s: text) -> int\nfn say(s) = puts(s)\nsay(\"hi\")");
    assert!(
        report("c fn abs(n: int) -> int\nabs(\"x\")").contains("n in abs is a C int, so it needs a number")
    );
    assert!(report("c fn abs(n: int) -> int\nabs(1, 2)").contains("abs needs 1 value(s) (n), but got 2."));
    assert!(report("c fn abs(n: int) -> int\nlet f = abs").contains("so it can only be called"));
    assert!(report("c fn abs(n: int) -> int\nabs(1) <x: 1>").contains("doesn't have settings"));
    assert!(report("use c <lnk: m>").contains("did you mean \"link\"?"));
    assert!(report("use c \"m.h\" <link: \"-o x\">").contains("link takes a C library's name"));
    assert!(report("fn f():\n    c fn abs(n: int) -> int").contains("top level"));
    // What C gives back has the type its c fn line says.
    assert!(report("c fn abs(n: int) -> int\nabs(1) + \"a\"").contains("add"));
}

#[test]
fn c_memory_rove_frees() {
    let lines = "c fn make() -> pointer <free: give_back>\nc fn give_back(p: pointer)\n";
    ok(&format!("{lines}let p = make()\ngive_back(p)"));
    ok("c fn give_back(p: pointer)\nc fn make() -> pointer <free: give_back> as made\nlet p = made()");
    assert!(report("c fn make() -> int <free: make>").contains("gives back a pointer"));
    assert!(report("c fn make() -> pointer <free: nope>").contains("none called \"nope\""));
    assert!(!report("c fn two(a: pointer, b: int)\nc fn make() -> pointer <free: two>").is_empty());
    assert!(!report("c fn text_in(a: text)\nc fn make() -> pointer <free: text_in>").is_empty());
}

#[test]
fn operators_on_types() {
    let vec = "type Vec:\n    x\n    + = plus\n    * = times\nfn plus(a, b) = Vec(a.x + b.x)\nfn times(a, b) = a\n";
    ok(&format!("{vec}let v = Vec(1)\nprint((v + v).x, (v * 2).x, (2 * v).x)"));
    // A value that could be a Vec makes one, not a number.
    ok(&format!("{vec}fn f(a) = (a * 2).x\nfn g(a):\n    var total = 0\n    total += a\n    return total.x"));
    assert!(report("fn f(a) = (a * 2).x").contains("a number doesn't have anything"));
    // What a type doesn't say is still a mistake.
    assert!(report(&format!("{vec}print(Vec(1) / 2)")).contains("divide"));
    assert!(report(&format!("{vec}print(-Vec(1))")).contains("Vec"));
    assert!(report("type A:\n    x\n    + = nope").contains("none called \"nope\""));
    assert!(report("type A:\n    x\n    + = f\nfn f(a) = a").contains("it takes 1"));
}

#[test]
fn standard_library() {
    ok("use files\nprint(files.read(\"a.txt\").split(\",\"))");
    ok("var xs = [1]\nprint(xs.pop())\nprint(\" a \".trim().slice(0, 1))");
    assert!(report("use files\nfiles.read(5)").contains("files.read needs text here, but this is a number."));
    assert!(report("use files\nfiles.write(\"a\", 5)").contains("text(...)"));
    assert!(report("let xs = [1]\nxs.pop()").contains("so it can't change"));
    assert!(report("\"a\".split()").contains(".split() needs 1 value"));
    assert!(report("use random\nrandom.pick(3)").contains("random.pick needs a list"));
}

#[test]
fn review_fixes() {
    assert!(report("c fn int(x: int) -> int").contains("can't be the name of a C function"));
    assert!(report("c fn round(x: double) -> double").contains("as c_round"));
    ok("c fn round(x: double) -> double as c_round\nprint(c_round(2.5))");
    assert!(report("use random\nlet xs = [1, 2]\nrandom.shuffle(xs)")
        .contains("let shuffled = random.shuffle(xs)"));
}

#[test]
fn dictionaries() {
    ok("var d = {\"a\": 1}\nd[\"b\"] = 2\nprint(d.get(\"c\", 0), d.keys(), d.length)\nfor k in d:\n    print(k)");
    ok("type Box:\n    things: dict\nprint(Box(things: {}).things.length)");
    assert!(report("let d = {\"a\": 1}\nd[\"b\"] = 2").contains("made with let"));
    assert!(report("let d = {\"a\": 1}\nd.remove(\"a\")").contains("made with let"));
    assert!(report("let d = {[1]: 2}").contains("key can't be a list"));
    assert!(report("let d = {\"a\": 1, \"a\": 2}").contains("written twice"));
    assert!(report("let d = {\"a\": 1}\nprint(d.keyz())").contains("did you mean \".keys()\"?"));
    assert!(report("let d = {\"a\": 1}\nprint(d.upper())").contains("a dictionary doesn't have"));
}

#[test]
fn errors_as_values() {
    ok("fn f(x):\n    let v = g(x)?\n    return ok(v)\nfn g(x) = ok(x)\nmatch f(1):\n    ok(v) => print(v)\n    err(e) => print(e)");
    ok("print(attempt(fn() = stop(\"no\")))");
    assert!(report("fn f():\n    let v = 5?\n    return v").contains("does nothing here"));
    assert!(report("match ok(1):\n    ok(a, b) => print(a)").contains("holds one value"));
}

#[test]
fn names_from_other_languages() {
    assert!(report("print(len([1]))").contains("like: items.length"));
    assert!(report("for i in range(3):\n    print(i)").contains("three dots"));
    assert!(report("let x = None").contains("Rove calls the empty value nothing"));
    assert!(report("let x = True").contains("Rove writes true in small letters."));
    assert!(report("print(str(3))").contains("text(value) turns any value into text."));
    assert!(report("console.log(1)").contains("Rove shows values with print"));
    assert!(report("fn f():\n    pass").contains("Rove has no pass."));
    assert!(report("print(\"5\" * 2)").contains(".repeat(3)"));
    assert!(report("print(\"5\" - 2)").contains("number(age)"));
    assert!(report("print(\"5\" > 2)").contains("number(age)"));
    assert!(report("print(1 < 2 < 3)").contains("0 < x and x < 10"));
    assert!(report("let d = {\"go\": 1}\nd.go(1)").contains("write d[\"go\"](...)"));
    // A name that's only used, never called, isn't mistaken for a function.
    ok("let len = 3\nprint(len)");
    // An unknown function gets a fix that makes a function.
    assert!(report("frobnicate(2)").contains("fn frobnicate(...):"));
    assert!(report("let l = [1]\nl.push(2)").contains("did you mean \".add()\"?"));
    assert!(report("let s = \"a\"\nprint(s.toUpperCase())").contains("did you mean \".upper()\"?"));
}

#[test]
fn a_library_called_like_a_function() {
    // These used to get past the checker and crash the translators.
    assert!(report("use system\nsystem(1)").contains("system is a library"));
    assert!(report("use math\nprint(math(2))").contains("math is a library"));
    assert!(report("fn f() <mode: a | b = a>:\n    settings(1)\nf()").contains("settings holds this function's settings"));
}

#[test]
fn let_values_given_to_functions_that_change_them() {
    let note = "fn note(o, why):\n    o[\"notes\"].add(why)\n";
    let r = report(&format!("{note}let o = {{\"notes\": []}}\nnote(o, 1)"));
    assert!(r.contains("\"o\" was made with let, but note changes it."), "{r}");
    ok(&format!("{note}var o = {{\"notes\": []}}\nnote(o, 1)"));
    // Through another function, a loop, and a part of the value.
    let all = "fn all(os):\n    note(os[0], 1)\n";
    assert!(report(&format!("{note}{all}let os = [{{}}]\nall(os)")).contains("but all changes it"));
    // Only sometimes, or after a line that can leave: a note, and it runs.
    for body in ["    if why:\n        o.add(1)", "    for x in o:\n        x.add(1)", "    let n = why?\n    o.add(n)", "    print(if why: o.add(1) else: 2)", "    print(why or else o.add(1))"] {
        let info = checked(&format!("fn f(o, why):\n{body}\nlet xs = [[1]]\nf(xs, true)")).unwrap();
        assert!(info.notes.iter().any(|n| n.message.contains("f can change it")), "{body}: {:?}", info.notes);
    }
    // A copy, a new value under the same name, and a number.
    for body in ["    var mine = o\n    mine.add(1)", "    o = []\n    o.add(1)"] {
        let info = checked(&format!("fn f(o):\n{body}\nlet xs = [1]\nf(xs)")).unwrap();
        assert!(info.notes.is_empty(), "{body}: {:?}", info.notes);
    }
}

#[test]
fn fields_of_types_from_further_away() {
    // geo gives back a value of a type from a library this file can't see.
    let far = rove_reader::read("type Request:\n    query").unwrap();
    let mut imports = Imports::new();
    imports.insert("far".into(), Import::Rove(interface(&far, &check(&far).unwrap(), 0, "far")));
    let near = rove_reader::read("use far\nfn make() = far.Request(1)").unwrap();
    let near = interface(&near, &check_with(&near, &imports).unwrap(), 1, "near");
    let imports: Imports = [("near".to_string(), Import::Rove(near))].into();
    let program = rove_reader::read("use near\nprint(near.make().query)").unwrap();
    assert!(check_with(&program, &imports).is_ok());
    let program = rove_reader::read("use near\nprint(near.make().qwery)").unwrap();
    let info = check_with(&program, &imports).unwrap();
    assert!(info.notes[0].pointer.as_deref().unwrap().contains("did you mean \".query\""), "{:?}", info.notes);
    // A file for others to use can be handed anything.
    let info = checked("fn show(x) = x.query").unwrap();
    assert!(info.notes.is_empty(), "{:?}", info.notes);
}

#[test]
fn keys_read_like_fields() {
    ok("let d = {\"a\": 1, \"type\": 2}\nprint(d.a + d.type)");
    ok("var d = {}\nd.a = 1\nd.a += 2");
    ok("fn total(row) = row.price * row.count");
    assert!(report("let d = {\"a\": 1}\nd.a = 2").contains("made with let"));
    assert!(report("print([1].first)").contains("a list doesn't have anything called \".first\"."));
    assert!(report("fn f(x) = x.lenght\nprint(f([1]))").contains("did you mean \".length\"?"));
    // A slip in a field's name is pointed out. A key that's only close isn't.
    let notes = |code: &str| checked(&format!("type P:\n    score\n    name\n{code}")).unwrap().notes.len();
    assert_eq!(notes("fn f(p) = p.scoer"), 1);
    assert_eq!(notes("fn f(p) = p.scpre"), 1);
    assert_eq!(notes("fn f(p) = p.nmae"), 1);
    assert_eq!(notes("fn f(p) = p.scores"), 0);
    assert_eq!(notes("fn f(p) = p.game"), 0);
    // So is one in a key, when the file has the right one too.
    assert_eq!(notes("fn f(r) = r.price * r.price\nfn g(r) = r.prise"), 1);
    assert_eq!(notes("let r = {\"price\": 1}\nprint(r.prise)"), 1);
    // Each once: only the first is pointed out.
    assert_eq!(notes("fn f(r) = r.prise\nfn g(r) = r.price"), 1);
    assert_eq!(notes("fn f(r) = [r.value1, r.placed]\nfn g(r) = [r.value2, r.places]"), 0);
    // Used twice, or in the SQL that gave it: it's right.
    assert_eq!(notes("fn f(r) = r.price * r.price * r.prise\nfn g(r) = r.prise"), 0);
    assert_eq!(notes("fn f(r) = [r.price, r.price, \"SELECT prise FROM shop\"]\nfn g(r) = r.prise"), 0);
}

#[test]
fn names_that_may_be_nothing() {
    let look = "fn look(id):\n    if id == 0:\n        return nothing\n    return {\"name\": \"Mia\"}\n";
    let notes = |code: &str| checked(&format!("{look}{code}")).unwrap().notes;
    let found = notes("fn f(id):\n    let row = look(id)\n    return row.name");
    assert!(found[0].message.contains("row may be nothing: look can give that back"), "{found:?}");
    assert_eq!(notes("fn again(id) = look(id)\nfn f(id):\n    let row = again(id)\n    return row[\"name\"]").len(), 1);
    for checks in [
        "    if row == nothing:\n        return 0\n",
        "    print(if row != nothing: 1 else: 2)\n",
        "    match row:\n        nothing => return 0\n        _ => print(1)\n",
        "    if row:\n        print(1)\n",
        "    let more = row or else {}\n    print(more)\n",
    ] {
        let found = notes(&format!("fn f(id):\n    let row = look(id)\n{checks}    return row.name"));
        assert!(found.is_empty(), "{checks}: {found:?}");
    }
    assert!(notes("fn f(id):\n    let row = look(id) or else stop(\"no {id}\")\n    return row.name").is_empty());
    assert!(notes("fn f(id):\n    let row = look(id)\n    return [row]").is_empty());
}

#[test]
fn values_in_the_wrong_place() {
    let made = "fn grid(things, shop) = map(things, fn(p) = card(p, shop))\nfn card(p, shop) = \"{p.name} {shop.currency}\"\nfn move(from, to) = \"{from} {to}\"\nfn half(n) = n / 2\nfn found() = filter([1], fn(x) = x > 1)\n";
    let notes = |code: &str| checked(&format!("{made}{code}")).unwrap().notes;
    let one = |code: &str, says: &str| {
        let found = notes(code);
        assert!(found.len() == 1 && found[0].message.contains(says), "{code}: {found:?}");
    };
    one("let shop = {\"currency\": \"INR\"}\nprint(grid(shop, found()))", "grid needs a list for things, but shop is a dictionary or a record.");
    // By what else is done with it.
    one("fn page(s, more):\n    print(s.name)\n    return grid(s, more)", "grid needs a list for things, but s is");
    one("print(half(\"a\"))", "half needs a number for n, but this is text.");
    one("fn f(to, from) = move(to, from)", "move gets \"to\" where \"from\" goes.");
    // By what the other calls give.
    one("fn tag(name, kids) = [name, kids]\nprint(tag(\"a\", [1]), tag(\"b\", [2]), tag([3], \"c\"))", "tag gets \"kids\" where \"name\" goes.");
    for fine in [
        "print(grid(found(), {\"currency\": \"INR\"}), half(3))",
        // It's looked at first, so it can be either.
        "fn all(v) = if kind(v) == \"list\": v else: [v.name]\nprint(all([1]), all({\"name\": 1}))",
        "fn show(v, plain) = if plain: v else: join(v)\nprint(show(\"a\", true), show([1], false))",
        // A function that turns its own values round.
        "fn swap(first, second) = if first > second: swap(second, first) else: first\nprint(swap(2, 1))",
        "fn far(a, b) = a - b\nprint(sort([1, 2]) <by: fn(x) = x>, map([1], fn(b) = far(b, 1)))",
        "var v = [1]\nv = 5\nprint(half(v))",
        "print(attempt(fn() = half(\"a\")))",
        "test \"it stops\":\n    expect half(\"a\") == 1",
        "fn made(kids = []) = [kids]\nprint(made(\"a\"), made(\"b\"))",
    ] {
        let found = notes(fine);
        assert!(found.is_empty(), "{fine}: {found:?}");
    }
}

#[test]
fn slices_to_the_end_and_letters_of_text() {
    ok("print([1, 2].slice(1), \"abc\".slice(1).upper(), \"abc\".slice_bytes(1))");
    assert!(report("print([1].slice())").contains(".slice() needs 1 or 2 values, but got 0."));
    assert!(report("print(\"a\".repeat())").contains(".repeat() needs 1 value, but got 0."));
    ok("print(take(\"abc\", 2).upper(), take([1], 1).length)");
    assert!(report("print(take(5, 2))").contains("take needs a list or text, but got a number."));
    assert!(report("print(take(\"abc\", 2).pop())").contains("text doesn't have an action called \".pop()\"."));
}

#[test]
fn choosing_a_value() {
    ok("let n = if 1 > 2: \"a\" else: \"b\"\nprint(n.upper())");
    assert!(report("let n = if 1 > 2: \"a\" else: \"b\"\nprint(n - 1)").contains("I can only subtract numbers"));
    // Two kinds: it could be either.
    ok("let n = if 1 > 2: \"a\" else: 1\nprint(n - 1)");
    assert!(report("print([1] or else 2)").contains("this is always a list"));
    ok("fn f(x) = if x: ok(1) else: err(\"no\")\nprint(f(true) or else 0)\nlet n = f(true) or else 0\nprint(n)");
    // Each side can still fail.
    assert!(report("fn f(x) = err(\"no\")\nf(1) or else f(2)").contains("this can fail"));
    ok("print({\"a\": 1} + {\"b\": 2})");
    assert!(report("print({\"a\": 1} + [2])").contains("I can't add"));
}

#[test]
fn lines_that_would_stop() {
    let notes = |source: &str| -> Vec<String> {
        let found = checked(source).unwrap().notes;
        found.into_iter().map(|n| n.message).filter(|m| m.contains("would stop") || m.contains("its end")).collect()
    };
    let xs = "let xs = [1, 2, 3]\n";
    assert!(notes(&format!("{xs}print(xs[3])"))[0].starts_with("there's no item at position 3 in xs"));
    assert!(notes(&format!("{xs}print(xs[2], xs[-3], xs[xs.length - 1])")).is_empty());
    assert!(notes("let s = \"hé\"\nprint(s[1], s[2])")[0].contains("position 2 in s"));
    assert!(notes("let d = {\"a\": 1}\nprint(d[\"b\"])")[0].contains("no key \"b\" in d"));
    assert!(notes("let e = []\nprint(1 / e.length)")[0].contains("e.length is 0"));
    assert!(notes("print(max([]))")[0].contains("no biggest item"));
    let mean = "fn mean(m, least = 1):\n    needs m.length >= least\n    return m.length\n";
    assert!(notes(&format!("{mean}print(mean([]))"))[0].contains("but m.length is 0 here"));
    assert!(notes(&format!("{mean}print(mean([1]), mean([1, 2], 2))")).is_empty());

    // Loops that go one too far, whatever is in the list.
    let f = |body: &str| format!("fn f(xs):\n{body}\nf([1])");
    for body in [
        "    for i in 0...xs.length:\n        print(xs[i])",
        "    for i in 1...xs.length:\n        let x = xs[i]\n        print(x)",
        "    for i in 0...xs.length - 1:\n        if xs[i] > xs[i + 1]:\n            return i",
        "    var i = 0\n    while i <= xs.length:\n        print(xs[i])\n        i += 1",
    ] {
        assert_eq!(notes(&f(body)).len(), 1, "{body}");
    }
    // These are right, or can't be told.
    for body in [
        "    for i in 0...xs.length - 1:\n        print(xs[i])",
        "    for i in 1...xs.length:\n        print(xs[i - 1])",
        "    for i in 0...xs.length:\n        if i < xs.length and xs[i] > 0:\n            print(xs[i])",
        "    for i in 0...xs.length:\n        if i == xs.length:\n            break\n        print(xs[i])",
        "    for i in 0...xs.length:\n        xs.add(1)\n        print(xs[i])",
        "    var i = 0\n    while i <= xs.length:\n        i += 1\n        print(xs[i - 1])",
        "    var i = 0\n    while i < xs.length:\n        print(xs[i])\n        i += 1",
    ] {
        assert!(notes(&f(body).replace("f([1])", "var ys = [1]\nf(ys)")).is_empty(), "{body}");
    }
    // A dictionary can have the numbers from 1 for keys.
    assert!(notes("fn f(d):\n    for i in 1...d.length:\n        print(d[i])\nf({1: 2})").is_empty());

    // Never runs, or stops on purpose.
    for rest in ["if xs.length > 3:\n    print(xs[3])", "print(xs.length > 3 and xs[3] > 1)", "print(attempt(fn() = xs[3]))", "fn f():\n    let xs = [1, 2, 3, 4]\n    print(xs[3])\nf()"] {
        assert!(notes(&format!("{xs}{rest}")).is_empty(), "{rest}");
    }
}

#[test]
fn parameters_can_say_their_kind() {
    let f = "fn add(item: text, price: number = 5, count = 1):\n    return \"{item} {price} {count}\"\n";
    let says = |rest: &str| report(&format!("{f}{rest}"));
    ok(&format!("{f}print(add(\"a\"), add(\"a\", 2), add(price: 2, item: \"a\"), add(\"a\", count: 2))"));
    assert!(says("print(add(3))").contains("add needs text for item, but this is a number."));
    assert!(says("print(add(item: 3))").contains("add needs text for item, but this is a number."));
    assert!(says("print(add(\"a\", cuont: 3))").contains("did you mean \"count\"?"));
    assert!(says("print(add(\"a\", item: \"b\"))").contains("item is given twice."));
    assert!(says("print(add(price: 3))").contains("add needs item too."));
    assert!(says("let g = fn(item) = item\nprint(g(item: \"a\"))").contains("item can't be named here."));
    ok(&format!("{f}let g = add\nprint(g(item: \"a\"))"));
    // The body knows what it was given, until it gets a new value.
    assert!(report("fn f(n: number):\n    return n.upper()\nprint(f(1))").contains("a number doesn't have an action"));
    ok("fn f(n: number):\n    n = text(n)\n    return n.upper()\nprint(f(1))");
    for (word, kind) in [("int", "number"), ("String", "text"), ("boolean", "bool"), ("array", "list"), ("object", "dict")] {
        assert!(report(&format!("fn f(x: {word}):\n    return x\nprint(f(1))")).contains(&format!("did you mean \"{kind}\"?")));
    }
    // One mistake is told once.
    let twice = report("fn f(x: numbr):\n    return x\nprint(f(1))");
    assert!(twice.contains("did you mean \"number\"?") && !twice.contains("mistakes"), "{twice}");
    assert!(report("fn f(x: text = 3):\n    return x\nprint(f())").contains("x should be text, but its default is a number."));
}

#[test]
fn a_kind_or_nothing() {
    for f in ["fn f(x: text or nothing):\n    return x\n", "fn f(x: text = nothing):\n    return x\n"] {
        ok(&format!("{f}print(f(nothing), f(\"a\"))"));
        assert!(report(&format!("{f}print(f(3))")).contains("f needs text for x, but this is a number."));
    }
    ok("type T:\n    a: text or nothing\n    b: number = nothing\nprint(T(nothing), T(\"a\", 3))");
    assert!(report("fn f(x: text):\n    return x\nprint(f(nothing))").contains("f needs text for x, but this is nothing."));
    // What it holds when it's there still can't go where another kind does.
    let notes = |source: &str| checked(source).unwrap().notes.into_iter().map(|n| n.message).collect::<Vec<_>>();
    let mixed = "fn g(code: dict or nothing):\n    return code\nfn f(code: text or nothing):\n    return g(code)\nprint(f(\"a\"))";
    assert!(notes(mixed)[0].contains("g needs a dictionary or a record for code, but code is text."));
}

#[test]
fn listed_words() {
    let with = |line: &str| {
        format!("type M:\n    state: writing | \"cut off\" = writing\nfn part(tag: div | p, class: text) = \"{{tag}}{{class}}\"\nvar m = M()\n{line}\n")
    };
    for line in ["print(part(\"div\", \"a\"), m)", "m.state = \"cut off\"\nprint(m)", "print(m.state == \"writing\")"] {
        ok(&with(line));
    }
    for (line, says) in [
        ("print(part(\"a\", \"div\"), m)", "tag is never \"a\"."),
        ("m.state = \"wrting\"\nprint(m)", "did you mean \"writing\"?"),
        ("print(\"wrote\" == m.state)", "state can be: writing, cut off"),
        ("match m.state:\n    \"done\" => print(1)", "state is never \"done\"."),
    ] {
        let said = report(&with(line));
        assert!(said.contains(says), "{said}");
    }
}

#[test]
fn what_a_dictionary_holds() {
    let with = |line: &str| {
        format!(
            "dict Message:\n    id: number\n    role: user | assistant\n    problem: text or nothing\n    type: any\n\
             dict Chat:\n    messages: list of Message\n    \"read-by\": list\n\
             fn shown(m: Message) = m.role\nfn newest(c: Chat) = c.messages[-1]\n\
             let one = {{\"id\": 1, \"role\": \"user\", \"problem\": nothing, \"type\": 1}}\n\
             var chat: Chat = {{\"messages\": [one], \"read-by\": []}}\nprint(shown(one), newest(chat))\n{line}\n"
        )
    };
    for line in [
        "print(chat.messages[0].problem or else \"none\", chat.get(\"other\", 1), chat[\"read-by\"])",
        "for m in chat.messages:\n    print(m.id + 1, m.type)",
        "print(shown(one + {\"more\": 1}))",
        "chat.messages[0].role = \"assistant\"",
        "let last: Message or nothing = nothing\nprint(last)",
        "let dict = 3\nprint(dict)",
        "print(map(chat.messages, fn(m) = m.id), sort(chat.messages) <by: fn(m) = m.id>)",
        "fn f(m: Message):\n    m = 3\n    return m.anything\nprint(f)",
    ] {
        ok(&with(line));
    }
    let lacks = "a Message doesn't have a key called";
    for (line, says) in [
        ("fn f(m: Message) = m.roel\nprint(f)", "did you mean \"role\"?"),
        ("fn f(m: Message) = m[\"stamp\"]\nprint(f)", "use .get(\"stamp\")"),
        ("for m in chat.messages:\n    print(m.idd)", lacks),
        ("print(chat.messages[0].idd)", lacks),
        ("print(map(chat.messages, fn(m) = m.idd))", lacks),
        ("print(sort(chat.messages) <by: fn(m) = m.idd>)", lacks),
        ("print(filter(chat.messages, fn(m) = m.id > 1)[0].idd)", lacks),
        ("let m = chat.messages[0]\nprint(m.idd)", lacks),
        ("print(shown({\"id\": 1, \"role\": \"user\", \"problem\": nothing}))", "has no \"type\", so it isn't a Message."),
        ("print(shown({\"id\": 1, \"rle\": \"user\", \"problem\": nothing, \"type\": 1}))", "did you mean \"role\"?"),
        ("print(shown({\"id\": \"a\", \"role\": \"user\", \"problem\": nothing, \"type\": 1}))", "id should be a number, but this is text."),
        ("print(shown(chat))", "this is a Chat, not a Message: it has no \"id\"."),
        ("print(newest({\"messages\": [3], \"read-by\": []}))", "each thing in this list should be a Message, but this is a number."),
        ("chat.messages[0].role = \"asistant\"", "did you mean \"assistant\"?"),
        ("chat.messages[0] = 5", "this should be a Message, but this is a number."),
        ("chat = 5", "chat should be a Chat, but this is a number."),
        ("match chat.messages[0].role:\n    \"usr\" => print(1)", "did you mean \"user\"?"),
        ("print(Message(1))", "Message says what a dictionary holds, so it isn't a value itself."),
        ("print(Message)", "write the dictionary out, like: {\"id\": ..."),
        ("fn f(m: list of Mesage) = m\nprint(f)", "did you mean \"Message\"?"),
        ("var n: number = \"a\"\nprint(n)", "n should be a number, but this is text."),
    ] {
        let said = report(&with(line));
        assert!(said.contains(says), "{line}\n{said}");
    }
}

#[test]
fn each_side_of_an_if_and_what_c_gives_back() {
    let f = "fn f(t: text, w: a | b) = \"{t}{w}\"\n";
    ok(&format!("{f}print(f(if 1 > 2: \"x\" else: \"y\", if 1 > 2: \"a\" else: \"b\"))"));
    assert!(report(&format!("{f}print(f(if 1 > 2: 5 else: \"y\", \"a\"))")).contains("t should be text, but this is a number."));
    assert!(report(&format!("{f}print(f(\"x\", if 1 > 2: \"a\" else: \"c\"))")).contains("w is never \"c\"."));
    let notes = |source: &str| checked(source).unwrap().notes.into_iter().map(|n| n.message).collect::<Vec<_>>();
    let c = "c fn malloc(size: long) -> pointer\nc fn free(p: pointer)\nlet mem = malloc(10)\nfn show(p, t: text):\n    free(p)\n    print(t)\n";
    assert_eq!(notes(&format!("{c}show(mem, \"x\")")), Vec::<String>::new());
    assert!(notes(&format!("{c}show(\"x\", mem)"))[0].contains("show needs something from C for p, but this is text."));
    // A list that says what's in it is a list, and a name keeps to its kind.
    let lists = "fn long(xs: list of text) = xs.length\nfn both(xs, by) = \"{long(xs)}{by}\"\nfn loud(t):\n    return t.upper()\n";
    assert_eq!(notes(&format!("{lists}print(both([\"a\"], 2), loud(\"a\"))")), Vec::<String>::new());
    let n = "fn made(x) = x\nvar n: number = made(1)\nn = made(2)\nprint(loud(n), both([], 1))";
    assert!(notes(&format!("{lists}{n}"))[0].contains("loud needs text for t, but n is a number."));
}

#[test]
fn dictionaries_of_a_library() {
    let lib = "dict Part:\n    size: number\ndict Whole:\n    parts: list of Part\nfn first(w: Whole) = w.parts[0]\n";
    assert!(with_lib(lib, "use geo\nfn f(w: geo.Whole) = w.parts[0].size\nlet w = {\"parts\": [{\"size\": 1}]}\nprint(f(w), geo.first(w))").is_ok());
    let wrong = |source: &str| with_lib(lib, source).expect_err("expected a mistake").message;
    assert_eq!(wrong("use geo\nfn f(w: geo.Whole) = w.parts[0].sze\nprint(f)"), "a Part doesn't have a key called \"sze\".");
    assert_eq!(wrong("use geo\nprint(geo.first({\"parts\": [{\"sise\": 1}]}))"), "a Part doesn't have a key called \"sise\".");
}

#[test]
fn kinds_from_a_library() {
    let lib = "type Point:\n    x: number\nfn far(p: Point, by: number = 1):\n    return p.x * by\n";
    assert!(with_lib(lib, "use geo\nfn f(p: geo.Point) = geo.far(by: 2, p: p)\nprint(f(geo.Point(1)))").is_ok());
    let wrong = |source: &str| with_lib(lib, source).expect_err("expected a mistake").message;
    assert_eq!(wrong("use geo\nprint(geo.far(3))"), "geo.far needs a Point for p, but this is a number.");
    assert_eq!(wrong("use geo\nfn f(p: geo.Pint) = p\nprint(f(1))"), "geo doesn't have anything called \"Pint\".");
    // Its Point isn't this file's Point.
    assert!(with_lib(lib, "use geo\ntype Point:\n    y: text\nprint(geo.far(geo.Point(1)), Point(\"a\"))").is_ok());
}

#[test]
fn a_dictionary_from_outside() {
    let rename = "dict Rename:\n    title: text\n";
    ok(&format!("{rename}fn f(x):\n    let sent = Rename.from(x)?\n    return ok(sent.title)\nprint(f(1))"));
    ok(&format!("{rename}match Rename.from(1):\n    ok(sent) => print(sent.title)\n    err(why) => print(why)"));
    let wrong = |line: &str| report(&format!("{rename}{line}"));
    assert!(wrong("Rename.from(1)").contains("Rename.from can fail, but nothing looks at whether it worked."));
    assert!(wrong("print(Rename.from())").contains("Rename.from needs 1 value, but got 0."));
    assert!(wrong("print(Rename.form(1))").contains("Rename only has .from(...) and .list_from(...)."));
    assert!(wrong("match Rename.from(1):\n    ok(s) => print(s.titel)\n    err(_) => print(1)").contains("did you mean \"title\"?"));
    assert!(wrong("fn f(x):\n    return ok(Rename.from(x)?.titel)\nprint(f(1))").contains("did you mean \"title\"?"));
    // A type, and a whole list of them.
    let point = "type P:\n    x: number\n    y: number = 0\n";
    ok(&format!("{point}print(P.from(1), P.list_from([]))"));
    let wrong = |line: &str| report(&format!("{point}{line}"));
    assert!(wrong("print(P.make(1))").contains("P only has .from(...) and .list_from(...)."));
    assert!(wrong("P.list_from([])").contains("P.list_from can fail, but nothing looks at whether it worked."));
    assert!(wrong("print(P.list_from())").contains("P.list_from needs 1 value, but got 0."));
    assert!(wrong("fn f(x):\n    return ok(P.from(x)?.z)\nprint(f(1))").contains("P doesn't have a field called \"z\"."));
    assert!(wrong("fn f(x):\n    for p in P.list_from(x)?:\n        print(p.z)\n    return ok(1)\nprint(f(1))").contains("\"z\""));
    assert!(wrong("match P.list_from([]):\n    ok(all) => print(all[0].z)\n    err(_) => print(1)").contains("\"z\""));
    let lib = "dict Part:\n    size: number\n";
    assert!(with_lib(lib, "use geo\nfn f(x) = geo.Part.from(x)\nprint(f(1))").is_ok());
    let said = with_lib(lib, "use geo\nfn f(x):\n    return ok(geo.Part.from(x)?.sze)\nprint(f(1))").expect_err("expected a mistake");
    assert_eq!(said.message, "a Part doesn't have a key called \"sze\".");
}

#[test]
fn attempt_given_a_value_instead_of_a_function() {
    assert!(report("let port = attempt(number(\"8080\")) or else 3000\nprint(port)").contains("attempt needs a function to run, but got"));
    ok("let port = attempt(fn() = number(\"8080\")) or else 3000\nprint(port)");
    ok("fn go() = 1\nprint(attempt(go))");
}

#[test]
fn a_listed_word_without_quotes_in_match() {
    let shape = "type Shape:\n    kind: circle | square\n\nfn name(s: Shape):\n    match s.kind:\n        ";
    let after = " => return \"round\"\n    return \"other\"\nprint(name(Shape(kind: \"square\")))";
    assert!(report(&format!("{shape}circle{after}")).contains("circle without quotes is a new name, which fits everything, not the word."));
    ok(&format!("{shape}\"circle\"{after}"));
}

#[test]
fn fixes_that_say_what_was_meant() {
    assert!(report("print(\"\\n\".join([\"a\"]))").contains("join(list) <with: "));
    assert!(report("use files\nfiles.write(\"a.json\", {\"a\": 1})").contains("json.text(...)"));
    assert!(report("use files\nfiles.write(\"a.txt\", 5)").contains("with text(...)"));
}

#[test]
fn what_functions_give_back() {
    fn told(source: &str) -> String {
        let checked = checked(source).expect("no other mistakes");
        checked.notes.iter().map(|n| n.message.clone()).collect::<Vec<_>>().join("\n")
    }
    let item = "type Item:\n    name: text\n    price: number\nfn label(i: Item) = \"{i.name}\"\nlet tea = Item(\"tea\", 3)\n";
    let with = |line: &str| told(&format!("{item}{line}"));
    assert_eq!(with("print(label(tea) + 1)"), "I can't add text and a number.");
    assert_eq!(with("fn first(all: list of Item) = all[0]\nprint(first([tea]).cost)"), "Item doesn't have a field called \"cost\".");
    assert_eq!(with("fn prices(all: list of Item) = map(all, fn(i) = i.price)\nprint(prices([tea])[0].upper())"), "a number doesn't have an action called \".upper()\".");
    assert_eq!(told("fn go(f: function) = f(1)\nprint(go(fn(a, b) = a + b))"), "go gives f 1 value each time it calls it, but this function takes 2.");
    assert_eq!(told("fn find(n):\n    if n == 1:\n        return 5\n    return nothing\nprint(find(2) + 1)"), "find can give back nothing, and nothing here checks.");
    // Nothing is said when it could be fine.
    assert_eq!(with("print(attempt(fn() = label(tea) + 1))"), "");
    assert_eq!(told("fn f(n):\n    if n > 1:\n        return \"many\"\n    return n\nprint(f(3).upper(), f(1) + 1)"), "");
    assert_eq!(told("fn f(x):\n    if kind(x) == \"text\":\n        return x.upper()\n    return x + 1\nlet a = \"b\"\nprint(f(a), f(1))"), "");
}
