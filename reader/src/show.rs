//! Print a syntax tree back out as Rove code.
//!
//! Every operator gets parentheses, so you can see exactly how the parser
//! grouped things: `1 + 2 * 3` comes back as `(1 + (2 * 3))`. Pipelines
//! come back as the plain calls they stand for.
//!
//! The output is itself valid Rove, and reading it again gives the same
//! tree. The tests lean on that.

use crate::ast::*;
use crate::tags::{TAG_CLOSE, TAG_OPEN};

pub fn show_program(program: &Program) -> String {
    let mut out = String::new();
    show_block(&program.statements, 0, &mut out);
    out
}

/// A condition on a line of its own, without the outer parentheses.
fn show_condition(condition: &Expr) -> String {
    let shown = show_expr(condition);
    match &condition.kind {
        ExprKind::Binary { .. } => shown[1..shown.len() - 1].to_string(),
        _ => shown,
    }
}

fn show_block(statements: &[Stmt], depth: usize, out: &mut String) {
    for stmt in statements {
        show_stmt(stmt, depth, out);
    }
}

fn line(depth: usize, text: &str, out: &mut String) {
    out.push_str(&"    ".repeat(depth));
    out.push_str(text);
    out.push('\n');
}

fn show_stmt(stmt: &Stmt, depth: usize, out: &mut String) {
    match &stmt.kind {
        StmtKind::Let { name, value, can_change, kind, maybe } => {
            let word = if *can_change { "var" } else { "let" };
            line(depth, &format!("{word} {} = {}", said(name, kind, *maybe), show_expr(value)), out);
        }
        StmtKind::Assign { target, op, value } => {
            line(depth, &format!("{} {} {}", show_expr(target), op.symbol(), show_expr(value)), out);
        }
        StmtKind::If { condition, body, else_body } => {
            show_if("if", condition, body, else_body.as_deref(), depth, out);
        }
        StmtKind::For { name, items, body } => {
            line(depth, &format!("for {} in {}:", name.text, show_expr(items)), out);
            show_block(body, depth + 1, out);
        }
        StmtKind::While { condition, body } => {
            line(depth, &format!("while {}:", show_expr(condition)), out);
            show_block(body, depth + 1, out);
        }
        StmtKind::Function(function) => show_function(function, depth, out),
        StmtKind::Return { value: Some(value) } => line(depth, &format!("return {}", show_expr(value)), out),
        StmtKind::Return { value: None } => line(depth, "return", out),
        StmtKind::Break => line(depth, "break", out),
        StmtKind::Continue => line(depth, "continue", out),
        StmtKind::UseC { header, settings, cpp } => {
            let mut text = if *cpp { "use cpp" } else { "use c" }.to_string();
            if let Some(header) = header {
                text.push_str(&format!(" \"{}\"", escape(header)));
            }
            if !settings.is_empty() {
                text.push_str(&format!(" {}", show_tag(settings)));
            }
            line(depth, &text, out);
        }
        StmtKind::CFunction(f) => {
            let params: Vec<String> =
                f.params.iter().map(|(n, t)| format!("{}: {}", n.text, t.text)).collect();
            let returns = f.returns.as_ref().map(|r| format!(" -> {}", r.text)).unwrap_or_default();
            let free = f.free.as_ref().map(|n| format!(" <free: {}>", n.text)).unwrap_or_default();
            let alias = f.rove_name.as_ref().map(|n| format!(" as {}", n.text)).unwrap_or_default();
            let word = if f.cpp { "cpp" } else { "c" };
            line(depth, &format!("{word} fn {}({}){returns}{free}{alias}", f.name.text, params.join(", ")), out);
        }
        StmtKind::Test { name, params, body } => {
            let any: Vec<String> = params.iter().map(Param::said).collect();
            let any = if any.is_empty() { String::new() } else { format!(" for any {}", any.join(", ")) };
            line(depth, &format!("test \"{}\"{any}:", escape(name)), out);
            show_block(body, depth + 1, out);
        }
        StmtKind::Expect { condition } => {
            line(depth, &format!("expect {}", show_condition(condition)), out)
        }
        // The function after it, called `pretend files.read`, says it all.
        StmtKind::Pretend { .. } => {}
        StmtKind::Promise { needs, condition, .. } => {
            let word = if *needs { "needs" } else { "promises" };
            line(depth, &format!("{word} {}", show_condition(condition)), out)
        }
        StmtKind::TryPromises { function, .. } => {
            line(depth, &format!("try {}'s promises", function.text), out)
        }
        StmtKind::Section { name, body } => {
            line(depth, &format!("{}:", name.text), out);
            show_block(body, depth + 1, out);
        }
        StmtKind::Using { feature, settings, body, section } => {
            let mut head = format!("using {} {}", feature.text, show_tag(settings));
            if let Some(section) = section {
                head.push_str(&format!(" in {}", section.text));
            }
            match body {
                Some(body) => {
                    line(depth, &format!("{head}:"), out);
                    show_block(body, depth + 1, out);
                }
                None => line(depth, &head, out),
            }
        }
        StmtKind::Type(decl) => {
            line(depth, &format!("{} {}:", if decl.dict { "dict" } else { "type" }, decl.name.text), out);
            for field in &decl.fields {
                let mut text = field.said();
                if let Some(default) = &field.default {
                    text.push_str(&format!(" = {}", show_expr(default)));
                }
                line(depth + 1, &text, out);
            }
            for operator in &decl.operators {
                line(depth + 1, &format!("{} = {}", operator.op.symbol(), operator.function.text), out);
            }
        }
        StmtKind::Match { subject, arms } => {
            line(depth, &format!("match {}:", show_expr(subject)), out);
            for arm in arms {
                let guard = arm.guard.as_ref().map(|g| format!(" if {}", show_expr(g))).unwrap_or_default();
                line(depth + 1, &format!("{}{guard} =>", show_pattern(&arm.pattern)), out);
                show_block(&arm.body, depth + 2, out);
            }
        }
        StmtKind::Use { module } => line(depth, &format!("use {}", module.text), out),
        StmtKind::Expr(expr) => line(depth, &show_expr(expr), out),
    }
}

pub fn show_pattern(pattern: &Pattern) -> String {
    match &pattern.kind {
        PatternKind::Anything => "_".into(),
        PatternKind::Bind(name) => name.text.clone(),
        PatternKind::Value(value) => show_expr(value),
        PatternKind::Range(start, end) => format!("{}...{}", show_expr(start), show_expr(end)),
        PatternKind::List { items, rest } => {
            let mut parts: Vec<String> = items.iter().map(show_pattern).collect();
            match rest {
                Some(Some(name)) => parts.push(format!("...{}", name.text)),
                Some(None) => parts.push("...".into()),
                None => {}
            }
            format!("[{}]", parts.join(", "))
        }
        PatternKind::Record { module, type_name, fields } => {
            let fields: Vec<String> =
                fields.iter().map(|(f, p)| format!("{}: {}", f.text, show_pattern(p))).collect();
            let module = module.as_ref().map(|m| format!("{}.", m.text)).unwrap_or_default();
            format!("{module}{}({})", type_name.text, fields.join(", "))
        }
        PatternKind::Either(options) => options.iter().map(show_pattern).collect::<Vec<_>>().join(" | "),
    }
}

fn show_if(
    lead: &str,
    condition: &Expr,
    body: &[Stmt],
    else_body: Option<&[Stmt]>,
    depth: usize,
    out: &mut String,
) {
    line(depth, &format!("{lead} {}:", show_expr(condition)), out);
    show_block(body, depth + 1, out);
    match else_body {
        Some([Stmt { kind: StmtKind::If { condition, body, else_body }, .. }]) => {
            show_if("else if", condition, body, else_body.as_deref(), depth, out);
        }
        Some(else_body) => {
            line(depth, "else:", out);
            show_block(else_body, depth + 1, out);
        }
        None => {}
    }
}

fn show_function(function: &Function, depth: usize, out: &mut String) {
    let word = if function.name.text.starts_with("pretend ") { "" } else { "fn " };
    let mut head = format!("{word}{}({})", function.name.text, show_params(&function.params));
    if !function.settings.is_empty() {
        let settings: Vec<String> = function
            .settings
            .iter()
            .map(|s| match &s.kind {
                DeclaredKind::Choice { choices, default } => {
                    let choices: Vec<&str> = choices.iter().map(|c| c.text.as_str()).collect();
                    format!("{}: {} = {}", s.name.text, choices.join(" | "), default.text)
                }
                DeclaredKind::Number { default } => {
                    format!("{}: number = {}", s.name.text, show_expr(default))
                }
                DeclaredKind::Text { default } => {
                    let text = Expr { kind: ExprKind::Text(default.clone()), span: s.name.span };
                    format!("{}: text = {}", s.name.text, show_expr(&text))
                }
            })
            .collect();
        head = format!("{head} {TAG_OPEN}{}{TAG_CLOSE}", settings.join(", "));
    }

    if function.server {
        head = format!("server {head}");
    }
    match function.body.as_slice() {
        [Stmt { kind: StmtKind::Return { value: Some(value) }, .. }] if function.one_line => {
            line(depth, &format!("{head} = {}", show_expr(value)), out);
        }
        body => {
            line(depth, &format!("{head}:"), out);
            show_block(body, depth + 1, out);
        }
    }
}

fn show_params(params: &[Param]) -> String {
    let params: Vec<String> = params
        .iter()
        .map(|p| {
            let default = p.default.as_ref().map_or(String::new(), |d| format!(" = {}", show_expr(d)));
            p.said() + &default
        })
        .collect();
    params.join(", ")
}

fn show_tag(settings: &[Setting]) -> String {
    let settings: Vec<String> =
        settings.iter().map(|s| format!("{}: {}", s.name.text, show_expr(&s.value))).collect();
    format!("{TAG_OPEN}{}{TAG_CLOSE}", settings.join(", "))
}

fn show_list(items: &[Expr]) -> String {
    items.iter().map(show_expr).collect::<Vec<_>>().join(", ")
}

pub fn show_expr(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Whole(n) => n.to_string(),
        ExprKind::Decimal(n) => decimal(*n),
        ExprKind::Text(text) => format!("\"{}\"", escape(text)),
        ExprKind::TextWithSlots(parts) => {
            let mut out = String::from("\"");
            for part in parts {
                match part {
                    TextPart::Plain(text) => out.push_str(&escape(text)),
                    TextPart::Slot { expr, format } if format.is_empty() => {
                        out.push_str(&format!("{{{}}}", show_expr(expr)));
                    }
                    TextPart::Slot { expr, format } => {
                        out.push_str(&format!("{{{} {}}}", show_expr(expr), show_tag(format)));
                    }
                }
            }
            out.push('"');
            out
        }
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::Nothing => "nothing".into(),
        ExprKind::Name(name) | ExprKind::Word(name) => name.clone(),
        ExprKind::List(items) => format!("[{}]", show_list(items)),
        ExprKind::Dict(entries) => {
            let shown: Vec<String> =
                entries.iter().map(|(k, v)| format!("{}: {}", show_expr(k), show_expr(v))).collect();
            format!("{{{}}}", shown.join(", "))
        }
        ExprKind::Unary { op: UnaryOp::Negative, operand } => format!("(-{})", show_expr(operand)),
        ExprKind::Unary { op: UnaryOp::Not, operand } => format!("(not {})", show_expr(operand)),
        ExprKind::Binary { op, left, right } => {
            format!("({} {} {})", show_expr(left), op.symbol(), show_expr(right))
        }
        ExprKind::IfValue { condition, yes, no } => {
            format!("(if {}: {} else: {})", show_expr(condition), show_expr(yes), show_expr(no))
        }
        ExprKind::Range { start, end } => format!("({}...{})", show_expr(start), show_expr(end)),
        ExprKind::Call { func, args } => match (&func.kind, args.as_slice()) {
            // Running a section: `<setup>`, or `data |> <step>`.
            (ExprKind::Name(name), []) if name.starts_with('<') => name.clone(),
            (ExprKind::Name(name), [data]) if name.starts_with('<') => {
                format!("({} |> {name})", show_expr(data))
            }
            (ExprKind::Name(name), [Expr { kind: ExprKind::Lambda { body, .. }, .. }]) if name == "spawn" => {
                format!("spawn {}", show_expr(body))
            }
            (ExprKind::Name(name), [task]) if name == "await" => format!("(await {})", show_expr(task)),
            (ExprKind::Name(name), [tasks]) if name == "await first" => format!("(await first({}))", show_expr(tasks)),
            _ => format!("{}({})", show_expr(func), show_list(args)),
        },
        ExprKind::Index { target, index } => format!("{}[{}]", show_expr(target), show_expr(index)),
        ExprKind::Field { target, name } => format!("{}.{}", show_expr(target), name.text),
        ExprKind::Try(inner) => format!("{}?", show_expr(inner)),
        ExprKind::Tagged { expr, settings } => format!("{} {}", show_expr(expr), show_tag(settings)),
        ExprKind::Named { name, value } => format!("{}: {}", name.text, show_expr(value)),
        ExprKind::Lambda { params, body } => format!("fn({}) = {}", show_params(params), show_expr(body)),
    }
}

fn escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '"' | '\\' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// A decimal as Rove reads it: digits and a point, never an exponent
/// (Rove has no 1e20), like 100000000000000000000.0 or 0.0000001.
fn decimal(n: f64) -> String {
    let text = format!("{n}");
    if n.is_finite() && !text.contains('.') { format!("{text}.0") } else { text }
}
