use crate::ast::*;
use crate::show::show_program;
use crate::span::Span;
use crate::{read, RoveError};

/// Read `source` and print it back, so tests can check the grouping.
fn shown(source: &str) -> String {
    match read(source) {
        Ok(program) => show_program(&program),
        Err(err) => panic!("couldn't read {source:?}:\n{}", err.report("test.rv", source)),
    }
}

fn error(source: &str) -> RoveError {
    match read(source) {
        Ok(program) => panic!("expected an error, but read:\n{}", show_program(&program)),
        Err(err) => err,
    }
}

fn first_expr(source: &str) -> Expr {
    match read(source).unwrap().statements.remove(0).kind {
        StmtKind::Expr(expr) => expr,
        other => panic!("not an expression statement: {other:?}"),
    }
}

#[test]
fn precedence() {
    assert_eq!(shown("1 + 2 * 3"), "(1 + (2 * 3))\n");
    assert_eq!(shown("-x * y"), "((-x) * y)\n");
    assert_eq!(shown("a or b and not c"), "(a or (b and (not c)))\n");
    assert_eq!(shown("n % 15 == 0"), "((n % 15) == 0)\n");
    assert_eq!(shown("1...n + 1"), "(1...(n + 1))\n");
    assert_eq!(shown("(1 + 2) * 3"), "((1 + 2) * 3)\n");
}

#[test]
fn postfix_chains() {
    assert_eq!(shown("a.b(c)[0].d"), "a.b(c)[0].d\n");
    assert_eq!(shown("name.upper()"), "name.upper()\n");
}

#[test]
fn statements() {
    let source = "\
let x = 1
var y = 2
y += x
items[0] = 3
while y < 10:
    y *= 2
for i in 1...3:
    if i == 2:
        continue
    break
";
    assert_eq!(
        shown(source),
        "\
let x = 1
var y = 2
y += x
items[0] = 3
while (y < 10):
    y *= 2
for i in (1...3):
    if (i == 2):
        continue
    break
"
    );
}

#[test]
fn else_if_chains() {
    let source = "\
if a:
    x()
else if b:
    y()
else:
    z()
";
    assert_eq!(shown(source), source);
}

#[test]
fn functions() {
    assert_eq!(shown("fn double(x) = x * 2"), "fn double(x) = (x * 2)\n");
    assert_eq!(
        shown("fn area(width, height = width):\n    return width * height"),
        "fn area(width, height = width):\n    return (width * height)\n"
    );
    assert_eq!(shown("filter(xs, fn(s) = s > 50)"), "filter(xs, fn(s) = (s > 50))\n");
}

#[test]
fn function_settings() {
    assert_eq!(
        shown("fn greet(name) <style: friendly | formal>:\n    print(name)"),
        "fn greet(name) <style: friendly | formal = friendly>:\n    print(name)\n"
    );
    let source = "fn greet(name) <style: friendly | formal = formal, loud: no | yes> = name\n";
    assert_eq!(
        shown(source),
        "fn greet(name) <style: friendly | formal = formal, loud: no | yes = no> = name\n"
    );
}

#[test]
fn tags_on_calls() {
    assert_eq!(shown("sort(x) <order: high_first>"), "sort(x) <order: high_first>\n");
    assert_eq!(
        shown("sort(x) <method: merge, order: low_first>"),
        "sort(x) <method: merge, order: low_first>\n"
    );
    assert_eq!(shown("join(xs) <with: \" and \">"), "join(xs) <with: \" and \">\n");
    assert_eq!(shown("sort(w) <by: fn(w) = w.length>"), "sort(w) <by: fn(w) = w.length>\n");

    let expr = first_expr("sort(x) <order: high_first>");
    let ExprKind::Tagged { settings, .. } = expr.kind else { panic!("expected a tag") };
    assert_eq!(settings[0].value.kind, ExprKind::Word("high_first".into()));
    assert_eq!(expr.span, Span::new(1, 9, 1));
}

#[test]
fn a_word_in_a_tag_is_only_a_word_when_it_stands_alone() {
    let expr = first_expr("f() <size: n * 2>");
    let ExprKind::Tagged { settings, .. } = expr.kind else { panic!("expected a tag") };
    assert!(matches!(settings[0].value.kind, ExprKind::Binary { .. }));
}

#[test]
fn less_than_is_not_a_tag() {
    assert_eq!(shown("if a < b:\n    c()"), "if (a < b):\n    c()\n");
    assert_eq!(shown("x < y"), "(x < y)\n");
    assert_eq!(shown("f() < limit"), "(f() < limit)\n");
}

#[test]
fn greater_than_inside_a_tag() {
    // Bare > would close the tag, but inside brackets it compares again.
    assert_eq!(shown("f() <keep: fn(x) = (x > 3)>"), "f() <keep: fn(x) = (x > 3)>\n");
    assert_eq!(shown("f() <keep: g(x > 3)>"), "f() <keep: g((x > 3))>\n");
}

#[test]
fn pipelines_become_calls() {
    let source = "\
let top = scores
    |> filter(fn(s) = s > 50)
    |> sort() <order: high_first>
    |> take(3)
";
    assert_eq!(
        shown(source),
        "let top = take(sort(filter(scores, fn(s) = (s > 50))) <order: high_first>, 3)\n"
    );
}

#[test]
fn using() {
    assert_eq!(shown("using sort <method: quick>"), "using sort <method: quick>\n");
    assert_eq!(
        shown("using sort <method: quick>:\n    sort(a)\nsort(b)"),
        "using sort <method: quick>:\n    sort(a)\nsort(b)\n"
    );
}

#[test]
fn text_and_slots() {
    assert_eq!(shown(r#"print("Hi {name}!")"#), "print(\"Hi {name}!\")\n");
    assert_eq!(shown(r#""{a + b}""#), "\"{(a + b)}\"\n");
    assert_eq!(shown(r#""a\nb \{literal\}""#), "\"a\\nb \\{literal\\}\"\n");

    let expr = first_expr(r#""x""#);
    assert_eq!(expr.kind, ExprKind::Text("x".into()));
    let expr = first_expr(r#""""#);
    assert_eq!(expr.kind, ExprKind::Text("".into()));
}

#[test]
fn slot_tags_split_formatting_from_settings() {
    // On a plain value, the whole tag is formatting.
    let expr = first_expr(r#""{avg <digits: 1>}""#);
    let ExprKind::TextWithSlots(parts) = expr.kind else { panic!() };
    let TextPart::Slot { expr, format } = &parts[0] else { panic!() };
    assert_eq!(expr.kind, ExprKind::Name("avg".into()));
    assert_eq!(format[0].name.text, "digits");

    // On a call, formatting settings come out and the rest stay on the call.
    assert_eq!(
        shown(r#""{take(xs, 2) <from: end, width: 8>}""#),
        "\"{take(xs, 2) <from: end> <width: 8>}\"\n"
    );
    assert_eq!(shown(r#""{round(x) <digits: 2>}""#), "\"{round(x) <digits: 2>}\"\n");
}

#[test]
fn slot_positions_point_into_the_file() {
    let expr = first_expr(r#"print("total: {  a + b}")"#);
    let ExprKind::Call { args, .. } = expr.kind else { panic!() };
    let ExprKind::TextWithSlots(parts) = &args[0].kind else { panic!() };
    let TextPart::Slot { expr, .. } = &parts[1] else { panic!() };
    // The + is the 20th character on the line.
    assert_eq!(expr.span, Span::new(1, 20, 1));
}

#[test]
fn spans() {
    let program = read("let x = 1\nprint(x)").unwrap();
    assert_eq!(program.statements[1].span, Span::new(2, 1, 5));
    let expr = first_expr("colours[3]");
    assert_eq!(expr.span, Span::new(1, 8, 1));
}

// ---- Errors ----

#[test]
fn single_equals_in_a_condition() {
    let err = error("if age = 12:\n    x()");
    assert_eq!(err.message, "a single = stores a value. To compare two values, use ==.");
    assert_eq!(err.span, Some(Span::new(1, 8, 1)));
}

#[test]
fn missing_colon() {
    let err = error("if x > 3\n    y()");
    assert_eq!(err.message, "I expected \":\" at the end of the if line, but found the end of the line.");
    assert_eq!(err.span, Some(Span::new(1, 9, 1)));
}

#[test]
fn block_problems() {
    assert_eq!(
        error("if x: y()").message,
        "the code inside this if should start on the next line, indented."
    );
    assert_eq!(error("for x in xs:\ny()").message, "I expected indented lines after this for.");
    assert!(error("x()\n    y()").message.starts_with("this line is indented more"));
    assert_eq!(
        error("else:\n    y()").message,
        "this else doesn't have an if above it at the same indentation."
    );
}

#[test]
fn keyword_typos() {
    let err = error("fn f(x):\n    retrun x");
    assert_eq!(err.pointer.as_deref(), Some("did you mean \"return\"?"));
    assert_eq!(err.span, Some(Span::new(2, 5, 6)));

    assert_eq!(
        error("let let = 3").message,
        "\"let\" is a special word in Rove, so it can't be used as a name."
    );
}

#[test]
fn words_from_other_languages() {
    assert_eq!(error("elif x:\n    y()").message, "Rove writes elif as two words: else if.");
    assert_eq!(error("def area(w):\n    return w").message, "Rove makes functions with fn.");
    for (code, fix) in [
        ("print(2 ** 3)", "math.pow(2, 3)"),
        ("print(2 ^ 3)", "math.pow(2, 3)"),
        ("print(7 // 2)", "math.floor(7 / 2)"),
        ("print(a <> b)", "!="),
        ("print(1 in xs)", "items.contains(x)"),
        ("print(x is nothing)", "=="),
        ("print([x for x in xs])", "map and filter"),
        ("print(1_000)", "without _"),
        ("print(0xff)", "255"),
        ("print(f\"hi\")", "take out the letter"),
        ("map(xs, lambda x: x)", "fn(x) = x * 2"),
        ("try:\n    f()", "attempt("),
        ("class A:\n    x = 1", "type Player:"),
        ("raise \"no\"", "stop("),
        ("print \"hi\"", "print needs brackets"),
        ("let a, b = 1, 2", "a line of its own"),
        ("a, b = b, a", "a line of its own"),
        ("for k, v in d:\n    f()", "for key in ages:"),
        ("print(\"{2 ** 3}\")", "math.pow(2, 3)"),
        ("f() g()", "each statement goes on its own line."),
    ] {
        let found = error(code).fix.unwrap_or_default();
        assert!(found.contains(fix), "{code}: {found}");
    }
    assert_eq!(error("function area(w):\n    return w").message, "Rove makes functions with fn.");
    // Using them as plain names is fine.
    assert_eq!(shown("def = 3"), "def = 3\n");
}

#[test]
fn tag_problems() {
    let err = error("sort(x) <order: high_first");
    assert_eq!(err.message, "I expected \">\" to close the settings tag, but found the end of the line.");

    let err = error("sort(x) <order: a, order: b>");
    assert_eq!(err.message, "the setting \"order\" is given twice in this tag.");

    let err = error("fn greet(n) <style: friendly | formal = formel>:\n    print(n)");
    assert_eq!(err.message, "the default \"formel\" isn't one of the choices (friendly, formal).");
    assert_eq!(err.pointer.as_deref(), Some("did you mean \"formal\"?"));

    assert_eq!(
        error("using sort").message,
        "I expected a settings tag after using sort, like: using sort <method: quick>"
    );
}

#[test]
fn text_problems() {
    let err = error(r#"print("{}")"#);
    assert_eq!(err.message, "there's nothing inside these { }.");
    assert_eq!(err.span, Some(Span::new(1, 8, 2)));

    assert_eq!(error(r#"print("{name")"#).message, "this { doesn't have a closing }.");
    assert_eq!(error(r#"print("a}")"#).message, "this } doesn't have an opening {.");
    assert_eq!(error(r#"print("\q")"#).message, "\"\\q\" isn't a special character I know.");

    let err = error(r#"print("{a b}")"#);
    assert_eq!(err.message, "I didn't expect \"b\" inside the { }.");
    assert_eq!(err.span, Some(Span::new(1, 11, 1)));
}

#[test]
fn other_problems() {
    assert_eq!(error("f(1) = 2").message, "I can only store a value in a variable, a list item or a field.");
    assert_eq!(error("x |> 3").message, "after |> I expected a function call, like sort() or take(3).");
    assert_eq!(error("fn f(a, a) = a").message, "the parameter \"a\" is listed twice.");
    assert_eq!(error("print(x) print(y)").message, "I didn't expect \"print\" here.");
    assert_eq!(error("let x = ").message, "I expected a value here, but found the end of the line.");
}

#[test]
fn less_than_with_a_colon_on_the_same_line() {
    // Not a tag: nothing closes it. So the message is about the if.
    let err = error("if x < y: print(x)").message;
    assert!(err.starts_with("the code inside this if should start on the next line"), "{err}");
}

#[test]
fn a_default_before_a_required_parameter() {
    let err = error("fn f(a = 1, b):\n    return b").message;
    assert!(err.contains("\"b\" needs a default too"), "{err}");
}

#[test]
fn a_comment_inside_a_slot() {
    let err = error("print(\"{a # b}\")").message;
    assert!(err.contains("# starts a comment"), "{err}");
    // A # in a text inside the { } is only a character.
    assert_eq!(shown("print(\"{join([\"#1\"])}\")"), "print(\"{join([\"#1\"])}\")\n");
}

#[test]
fn use_lines() {
    assert_eq!(shown("use math\nprint(math.sqrt(4))"), "use math\nprint(math.sqrt(4))\n");
    assert_eq!(error("import math").message, "Rove brings in a library with use.");
    assert!(error("use").message.starts_with("I expected a name after use"));
}

#[test]
fn match_cases() {
    let source = "match x:\n    \"a\" | \"b\" => print(1)\n    1...5 => print(2)\n    [first, ...rest] =>\n        print(first)\n    n if n > 9 => print(n)\n    _ => print(0)\n";
    let out = shown(source);
    assert_eq!(
        out,
        "match x:\n    \"a\" | \"b\" =>\n        print(1)\n    1...5 =>\n        print(2)\n    [first, ...rest] =>\n        print(first)\n    n if (n > 9) =>\n        print(n)\n    _ =>\n        print(0)\n"
    );
    // What it shows reads back the same.
    assert_eq!(shown(&out), out);
    assert!(error("match x:\n    1: print(1)\n").message.contains("=>"));
    assert!(error("match x:\n    a | 1 => print(1)\n").message.contains("can't be one of several"));
    assert!(error("match x:\n    2 + 1 => print(1)\n").message.contains("a case can be"));
    assert!(error("match x:\n    [...rest, a] => print(1)\n").message.contains("has to come last"));
}

#[test]
fn types_and_named_values() {
    let source = "type Player:\n    name: text\n    score: number = 0\n    tags\nlet p = Player(name: \"Zed\")\np.score = 3\n";
    let out = shown(source);
    assert_eq!(
        out,
        "type Player:\n    name: text\n    score: number = 0\n    tags\nlet p = Player(name: \"Zed\")\np.score = 3\n"
    );
    assert_eq!(shown(&out), out);
    assert_eq!(
        shown("match p:\n    Player(name: n, score) => print(n)\n"),
        "match p:\n    Player(name: n, score: score) =>\n        print(n)\n"
    );
    assert!(error("type player:\n    name\n").message.contains("capital letter, like Player"));
    assert!(error("type P:\n    a\n    a\n").message.contains("listed twice"));
    let vec = "type Vec:\n    x: number\n    + = plus\n    - = minus\n";
    assert_eq!(shown(vec), vec);
    assert!(error("type V:\n    x\n    += plus\n").message.contains("a space before the ="));
    assert!(error("type V:\n    x\n    + = plus\n    + = more\n").message.contains("listed twice"));
    assert!(error("type V:\n    x\n    + plus\n").message.contains("after +"));
    assert!(error("f(a: 1, 2)").message.contains("without a name can't come after"));
    assert!(error("f(a: 1, a: 2)").message.contains("given twice"));
}

#[test]
fn sections() {
    let source = "<setup>:\n    print(1)\n<setup>\nlet top = scores |> <keep> |> take(3)\nusing sort <method: radix> in <reports>\n";
    let out = shown(source);
    assert_eq!(
        out,
        "<setup>:\n    print(1)\n<setup>\nlet top = take((scores |> <keep>), 3)\nusing sort <method: radix> in <reports>\n"
    );
    assert_eq!(shown(&out), out);
}

#[test]
fn lowering_sections() {
    let mut program = read("<setup>:\n    print(1)\n<keep>:\n    filter(it, fn(x) = x > 1)\n").unwrap();
    crate::lower::lower(&mut program).unwrap();
    let out = show_program(&program);
    assert!(out.contains("fn <setup>():"), "{out}");
    assert!(out.contains("fn <keep>(it = nothing):"), "{out}");
    assert!(out.contains("return filter(it"), "{out}");
    // <setup> runs where it is written; <keep> waits for data.
    assert_eq!(out.matches("\n<setup>\n").count(), 1, "{out}");
    let mut twice = read("<a>:\n    print(1)\n<a>:\n    print(2)\n").unwrap();
    assert!(crate::lower::lower(&mut twice).unwrap_err().message.contains("already a section called <a>"));
    let mut missing = read("<a>:\n    print(1)\nusing sort <order: high_first> in <b>\n").unwrap();
    assert!(crate::lower::lower(&mut missing).unwrap_err().message.contains("section called <b>"));
}

#[test]
fn test_blocks() {
    let out = shown("test \"adding works\":\n    expect add(2, 3) == 5\n");
    assert_eq!(out, "test \"adding works\":\n    expect add(2, 3) == 5\n");
    assert_eq!(shown(&out), out);
    // Still ordinary names elsewhere.
    assert_eq!(
        shown("var test = 1\nexpect = 2\nprint(expect)\n"),
        "var test = 1\nexpect = 2\nprint(expect)\n"
    );
    assert_eq!(shown("test \"t\":\n    expect (a or b) and c\n"), "test \"t\":\n    expect (a or b) and c\n");
    assert!(error("<my step>:\n    print(1)\n").message.contains("one word"));
    assert!(error("print(<a>)\n").message.contains("isn't a value"));
}

#[test]
fn slots_can_hold_text_and_dictionaries() {
    for source in [
        r#"print("Mia is {ages["Mia"]}")"#,
        r#"print("{ {"a": 1}["a"] }")"#,
        "test \"t\":\n    expect {\"a\": 1} == {\"a\": 1}\n",
    ] {
        assert!(rove_reader_ok(source), "{source}");
    }
}

fn rove_reader_ok(source: &str) -> bool {
    crate::read(source).is_ok()
}

#[test]
fn habits_from_other_languages() {
    assert!(error("for i in 0..3:\n    x()").message.starts_with("Rove makes a range with three dots"));
    assert!(error("print(s[1:3])").message.contains(".slice(from, to)"));
    assert!(error("fn f(n: text?):\n    return n").message.contains("isn't written with a ? here"));
    assert!(error("fn f(n: list[text]):\n    return n").message.contains("can't say what kind of values are inside it"));
    assert!(error("fn f(n) -> int:\n    return n").message.contains("doesn't need a return type"));
    assert_eq!(error("i++").message, "Rove doesn't have ++. To add 1 to a variable, use += 1.");
    assert_eq!(error("i--").message, "Rove doesn't have --. To take 1 from a variable, use -= 1.");
    // A minus sign in front of a number still works.
    shown("print(3 - -2)\nprint(3 --2)");
}

#[test]
fn c_memory_that_rove_frees() {
    let line = "c fn tally_new() -> pointer <free: tally_free> as new_tally\n";
    assert_eq!(shown(line), line);
    assert!(error("c fn f() -> pointer <fre: g>\n").message.contains("doesn't have a setting called \"fre\""));
    assert!(error("c fn f() -> pointer <free: 5>\n").message.contains("needs the name of the c fn"));
}

#[test]
fn an_if_can_give_a_value() {
    assert_eq!(shown("let x = if a: 1 else: 2"), "let x = (if a: 1 else: 2)\n");
    assert_eq!(shown("x = if a: 1 else if b: 2 else: 3"), "x = (if a: 1 else: (if b: 2 else: 3))\n");
    assert_eq!(shown("f(if a or b: 1 + 2 else: 3, 4)"), "f((if (a or b): (1 + 2) else: 3), 4)\n");
    assert_eq!(error("let x = if a: 1").message, "an if that gives a value needs an else, so there's a value either way.");
    assert_eq!(error("let x = 1 if a else 2").message, "an if that gives a value starts with the question.");
    // It ends where the line does, so a block's if is still a statement.
    assert!(shown("if a:\n    b()\nelse:\n    c()").starts_with("if a:"));
}

#[test]
fn or_else_is_the_loosest_operator() {
    assert_eq!(shown("a or b or else c"), "((a or b) or else c)\n");
    assert_eq!(shown("a or else b or else c"), "((a or else b) or else c)\n");
    assert_eq!(shown("xs |> first() or else 0"), "(first(xs) or else 0)\n");
    assert_eq!(shown("f(x) <n: if a: 1 else: 2>"), "f(x) <n: (if a: 1 else: 2)>\n");
}

#[test]
fn a_question_with_less_than_is_no_tag() {
    assert_eq!(
        shown("x = if a < b: \"low\" else if c > d: \"high\" else: \"same\""),
        "x = (if (a < b): \"low\" else: (if (c > d): \"high\" else: \"same\"))\n"
    );
    assert_eq!(shown("x = if f(a) < b: 1 else: 2"), "x = (if (f(a) < b): 1 else: 2)\n");
    assert_eq!(shown("x = if a < b: f(c) <n: 1> else: 2"), "x = (if (a < b): f(c) <n: 1> else: 2)\n");
    assert_eq!(shown("x = if f(a) <n: 1> > b: 1 else: 2"), "x = (if (f(a) <n: 1> > b): 1 else: 2)\n");
    assert_eq!(shown("f(a) <n: if b: 1 else: 2>"), "f(a) <n: (if b: 1 else: 2)>\n");
    assert_eq!(shown("f(a) <n: b or else 2>"), "f(a) <n: (b or else 2)>\n");
}

#[test]
fn kinds_of_parameters() {
    assert_eq!(shown("fn f(a: number, b: geo.Point or nothing, c: text = \"x\") = a"), "fn f(a: number, b: geo.Point or nothing, c: text = \"x\") = a\n");
    assert_eq!(shown("type T:\n    a: text or nothing\n    b: list = []"), "type T:\n    a: text or nothing\n    b: list = []\n");
    assert_eq!(error("let f = fn(x: number) = x").message, "a function with no name doesn't say what kind of values it takes.");
    assert_eq!(error("fn f(x: text or number) = x").message, "a value here can be one kind, or nothing, like: text or nothing");
}

#[test]
fn dictionaries_and_names_that_say_what_they_hold() {
    let code = "dict Part:\n    type: \"text\" | image\n    \"content-type\": text or nothing\n    notes: list of geo.Note\n";
    assert_eq!(shown(code), code);
    let code = "let price: number = 5\nvar last: Part or nothing = nothing\nvar all: list of text = []\nlet dict = 5\n";
    assert_eq!(shown(code), code);
    assert_eq!(shown("var state: open | done = open\n"), "var state: open | done = \"open\"\n");
    for (code, says) in [
        ("dict note:\n    at: number", "a dict's name starts with a capital letter, like Note."),
        ("dict Note:\n    at: number = 3", "every Note has its own at, so there's no default for it here."),
        ("dict Note:\n    at\n    at", "the key \"at\" is listed twice."),
        ("dict Note:\nprint(1)", "I expected keys under this line, like:  name: text"),
        ("let x: list of list of text = []", "what is inside the lists of a list can't be said."),
        ("let x: list[text] = []", "list can't say what kind of values are inside it this way."),
    ] {
        assert_eq!(error(code).message, says);
    }
}

#[test]
fn fixes_that_say_what_was_meant() {
    let fix = |source: &str| error(source).fix.unwrap_or_default();
    assert!(fix("fn f():\n    return 1, 2").contains("make a list: [a, b]"));
    assert!(fix("type Dog:\n    name: text\n    fn speak(self):\n        return 1").contains("below the type"));
    assert!(fix("fn f(a: Optional[text]):\n    return a").contains("or nothing"));
}
