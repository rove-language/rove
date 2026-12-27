use super::*;

/// The settings of the call whose function name starts at `line:col`,
/// shown as `name=value(from)`.
fn settings_at(source: &str, line: usize, col: usize) -> String {
    let program = rove_reader::read(source).expect("reads");
    let checked = rove_checker::check(&program).expect("checks");
    let resolved = resolve(&program, &checked);
    show(resolved.call((line, col)))
}

fn show(chosen: &[Chosen]) -> String {
    let parts: Vec<String> = chosen
        .iter()
        .map(|c| {
            let value = match &c.value {
                Value::Word(w) => w.clone(),
                Value::Expr(e) => rove_reader::show::show_expr(e),
                Value::Default(d) => d.clone().unwrap_or_else(|| "-".into()),
            };
            let from = match c.from {
                From::Tag => "tag".to_string(),
                From::Using(line) => format!("line {line}"),
                From::Default => "default".to_string(),
            };
            format!("{}={value}({from})", c.name)
        })
        .collect();
    parts.join(" ")
}

#[test]
fn defaults_when_nothing_is_written() {
    assert_eq!(
        settings_at("sort([1])", 1, 1),
        "order=low_first(default) method=auto(default) stable=yes(default) by=-(default)"
    );
}

#[test]
fn a_tag_sets_only_what_it_names() {
    assert_eq!(
        settings_at("sort([1]) <order: high_first>", 1, 1),
        "order=high_first(tag) method=auto(default) stable=yes(default) by=-(default)"
    );
}

#[test]
fn closest_wins() {
    let source = "\
using sort <method: quick>
fn report(rows):
    using sort <order: high_first>:
        sort(rows)
        sort(rows) <method: merge>
    sort(rows)
sort([1])
";
    assert_eq!(
        settings_at(source, 4, 9),
        "order=high_first(line 3) method=quick(line 1) stable=yes(default) by=-(default)"
    );
    assert_eq!(
        settings_at(source, 5, 9),
        "order=high_first(line 3) method=merge(tag) stable=yes(default) by=-(default)"
    );
    assert_eq!(
        settings_at(source, 6, 5),
        "order=low_first(default) method=quick(line 1) stable=yes(default) by=-(default)"
    );
    assert_eq!(
        settings_at(source, 7, 1),
        "order=low_first(default) method=quick(line 1) stable=yes(default) by=-(default)"
    );
}

#[test]
fn using_lasts_until_the_end_of_its_block() {
    let source = "\
fn f(rows):
    using sort <order: high_first>
    sort(rows)
sort([1])
";
    assert_eq!(
        settings_at(source, 3, 5),
        "order=high_first(line 2) method=auto(default) stable=yes(default) by=-(default)"
    );
    assert_eq!(
        settings_at(source, 4, 1),
        "order=low_first(default) method=auto(default) stable=yes(default) by=-(default)"
    );
}

#[test]
fn later_using_at_the_same_level_wins() {
    let source = "using sort <order: high_first>\nusing sort <order: low_first>\nsort([1])";
    assert_eq!(
        settings_at(source, 3, 1),
        "order=low_first(line 2) method=auto(default) stable=yes(default) by=-(default)"
    );
}

#[test]
fn your_own_functions() {
    let source = "\
fn greet(name) <style: friendly | formal = friendly>:
    print(name)
greet(\"a\")
using greet <style: formal>
greet(\"b\")
";
    assert_eq!(settings_at(source, 3, 1), "style=friendly(default)");
    assert_eq!(settings_at(source, 5, 1), "style=formal(line 4)");
}

#[test]
fn using_one_function_leaves_others_alone() {
    let source = "using take <from: end>\nsort([1])\ntake([1], 1)";
    assert_eq!(
        settings_at(source, 2, 1),
        "order=low_first(default) method=auto(default) stable=yes(default) by=-(default)"
    );
    assert_eq!(settings_at(source, 3, 1), "from=end(line 1)");
}

#[test]
fn text_slots() {
    let source = "let x = 2.5\nusing text <digits: 2>\nprint(\"{x} {x <digits: 1>}\")";
    let program = rove_reader::read(source).unwrap();
    let checked = rove_checker::check(&program).unwrap();
    let resolved = resolve(&program, &checked);
    assert_eq!(show(resolved.slot((3, 9))), "digits=2(line 2) width=0(default) align=left(default) commas=no(default)");
    assert_eq!(show(resolved.slot((3, 13))), "digits=1(tag) width=0(default) align=left(default) commas=no(default)");
}

#[test]
fn a_slot_setting_the_call_takes_goes_to_the_call() {
    // `{round(x) <digits: 2>}`: round takes digits, so it rounds to 2
    // places, and the text doesn't format it again, even under `using text`.
    let source = "let x = 3.14159\nusing text <digits: 3>\nprint(\"{round(x) <digits: 2, width: 6>}\")\n";
    let program = rove_reader::read(source).expect("reads");
    let checked = rove_checker::check(&program).expect("checks");
    let resolved = resolve(&program, &checked);
    assert_eq!(show(resolved.call((3, 9))), "digits=2(tag)");
    assert_eq!(show(resolved.slot((3, 9))), "digits=-(default) width=6(tag) align=left(default) commas=no(default)");
}

#[test]
fn using_reaches_a_library_function() {
    let source = "use time\nusing time.date <zone: \"UTC\">\ntime.date(0)\ntime.date(0) <zone: \"local\">";
    let program = rove_reader::read(source).expect("reads");
    let imports = rove_library::catalog::MODULES
        .iter()
        .map(|m| (m.name.to_string(), rove_checker::Import::Builtin(m)))
        .collect();
    let checked = rove_checker::check_with(&program, &imports).expect("checks");
    let resolved = resolve(&program, &checked);
    assert_eq!(show(resolved.call((3, 6))), "zone=\"UTC\"(line 2)");
    assert_eq!(show(resolved.call((4, 6))), "zone=\"local\"(tag)");
}
