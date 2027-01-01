//! Turning statements and blocks into C: variables, assignments, if, loops,
//! match, tests, sections and the rest.

use super::*;

/// Is this `await ...` on a line of its own? Then a task that gave an
/// `err(...)` stops the program: nothing else looks at it.
pub(super) fn waits(expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::Call { func, .. }
        if matches!(&func.kind, ExprKind::Name(name) if name == "await" || name == "await first"))
}

impl<'a> Gen<'a> {
    /// The file's top-level code, as pieces that run one after another.
    /// Top-level names are C globals and each statement keeps its own C
    /// locals inside braces, so the code can be cut between statements.
    pub(super) fn top_block(&mut self, statements: &[Stmt]) -> Vec<String> {
        let mut chunks = Vec::new();
        let mut out = Code { indent: 1, ..Code::default() };
        self.scopes.push(HashMap::new());
        let mut functions = Vec::new();
        for stmt in statements {
            if let StmtKind::Function(function) = &stmt.kind {
                let id = c::ident(&function.name.text);
                let tag = &self.tag;
                let storage = Storage::TopFn { code: format!("fn_{tag}{id}"), value: format!("g_{tag}{id}") };
                self.globals.push(format!("static RV g_{tag}{id};"));
                self.bind(&function.name.text, key(function.name.span), storage);
                functions.push(function);
            }
        }
        for function in &functions {
            let id = c::ident(&function.name.text);
            let tag = self.tag.clone();
            let make = self.make_function_value(function, &format!("fn_{tag}{id}"), key(function.name.span));
            out.line(format!("g_{tag}{id} = {make};"));
        }
        for stmt in statements {
            self.statement(stmt, &mut out);
            if out.text.matches('\n').count() >= CHUNK_LINES {
                chunks.push(std::mem::take(&mut out.text));
            }
        }
        if !out.text.is_empty() {
            chunks.push(out.text);
        }
        for function in functions {
            let id = c::ident(&function.name.text);
            self.function(function, format!("fn_{}{id}", self.tag));
        }
        for stmt in statements {
            if let StmtKind::Type(decl) = &stmt.kind {
                self.type_decl(decl);
            }
        }
        self.scopes.pop();
        chunks
    }

    /// A `type`: its description for the runtime, and the function that
    /// fills in defaults for fields that weren't given.
    pub(super) fn type_decl(&mut self, decl: &TypeDecl) {
        let id = format!("{}{}", self.tag, c::ident(&decl.name.text));
        let n = decl.fields.len();
        self.type_forward.push(format!("static RvType T_{id};"));
        let names: Vec<String> = decl.fields.iter().map(|f| c::string(&f.name.text)).collect();
        let kinds: Vec<String> = decl
            .fields
            .iter()
            .map(|f| self.field_kind(f.kind.as_ref(), f.or_nothing()))
            .collect();
        let described = rove_checker::described(&decl.name.text);
        // What its operators call, in the order the runtime counts them.
        let mut operators = String::new();
        if !decl.operators.is_empty() {
            let codes: Vec<String> = TYPE_OPERATORS
                .iter()
                .map(|op| match decl.operators.iter().find(|o| o.op == *op) {
                    Some(o) => format!("fn_{}{}", self.tag, c::ident(&o.function.text)),
                    None => "NULL".to_string(),
                })
                .collect();
            for code in codes.iter().filter(|code| *code != "NULL") {
                self.type_defs.push(format!(
                    "static RV {code}(RvFunc *self, int argc, RV *argv, const RV *settings);"
                ));
            }
            self.type_defs
                .push(format!("static const RvCode TO_{id}[] = {{{}}};", codes.join(", ")));
            operators = format!(", TO_{id}");
        }
        if decl.dict {
            operators = ", NULL, true".to_string();
        } else {
            // For `Order.from(value)`.
            self.type_defs.push(format!("static RV make_{id}(RV *argv, RvWhere w);"));
            let operators_or_none = if operators.is_empty() { ", NULL" } else { &operators };
            let defaults = decl.defaults().map_or("NULL".to_string(), |d| c::string(&d));
            operators = format!("{operators_or_none}, false, {defaults}, make_{id}");
        }
        self.type_defs.push(format!(
            "static const char *const TF_{id}[] = {{{}}};\nstatic const RvFieldKind TK_{id}[] = {{{}}};\n\
             static RvType T_{id} = {{{}, {}, {n}, TF_{id}, TK_{id}{operators}}};",
            if n == 0 { "NULL".into() } else { names.join(", ") },
            if n == 0 { "{RVK_ANY, NULL}".into() } else { kinds.join(", ") },
            c::string(&decl.name.text),
            c::string(&described),
        ));
        if decl.dict {
            return;
        }
        let mut body = Code { indent: 1, ..Code::default() };
        body.line(format!("RV f[{}];", n.max(1)));
        // A default can use the fields above it.
        self.scopes.push(HashMap::new());
        for (i, field) in decl.fields.iter().enumerate() {
            let default = match &field.default {
                Some(default) => self.expr(default).code,
                None => "rv_nothing()".into(),
            };
            body.line(format!("f[{i}] = argv[{i}].kind == RV_UNSET ? {default} : argv[{i}];"));
            let decl_id = key(field.name.span);
            if self.captures.captured.contains(&decl_id) {
                let cell = self.fresh("c_field_");
                body.line(format!("RV *{cell} = rv_cell(f[{i}]);"));
                self.bind(&field.name.text, decl_id, Storage::Cell(cell));
            } else {
                self.bind(&field.name.text, decl_id, Storage::Local(format!("f[{i}]")));
            }
        }
        self.scopes.pop();
        body.line(format!("return rv_record_new(&T_{id}, f, w);"));
        let signature = format!("static RV make_{id}(RV *argv, RvWhere w)");
        self.functions.push(format!("/* type {} */\n{signature} {{\n{}}}\n", decl.name.text, body.text));
    }

    /// A block in a new scope. `setup` declares names first (a loop's variable).
    pub(super) fn block(
        &mut self,
        statements: &[Stmt],
        out: &mut Code,
        setup: impl FnOnce(&mut Self, &mut Code),
    ) {
        self.scopes.push(HashMap::new());
        setup(self, out);
        self.block_in_scope(statements, out);
        self.scopes.pop();
    }

    pub(super) fn block_in_scope(&mut self, statements: &[Stmt], out: &mut Code) {
        // Captured variables get their cells first, so functions made in this
        // block can hold on to them even if they're given values later.
        let mut early: HashMap<DeclId, String> = HashMap::new();
        for stmt in statements {
            if let StmtKind::Let { name, .. } = &stmt.kind {
                let decl = key(name.span);
                if self.captures.captured.contains(&decl) {
                    let cell = self.fresh(&format!("c_{}_", c::ident(&name.text)));
                    out.line(format!("RV *{cell} = rv_cell(rv_unset());"));
                    let depth = self.depth();
                    self.bindings.insert(
                        decl,
                        Binding { name: name.text.clone(), depth, storage: Storage::Cell(cell.clone()) },
                    );
                    early.insert(decl, cell);
                }
            }
        }

        // Functions can be called above where they're written.
        let mut functions = Vec::new();
        for stmt in statements {
            if let StmtKind::Function(function) = &stmt.kind {
                let decl = key(function.name.span);
                let id = c::ident(&function.name.text);
                let storage = if self.captures.captured.contains(&decl) {
                    let cell = self.fresh(&format!("c_{id}_"));
                    out.line(format!("RV *{cell} = rv_cell(rv_unset());"));
                    Storage::Cell(cell)
                } else {
                    let local = self.fresh(&format!("v_{id}_"));
                    out.line(format!("RV {local};"));
                    Storage::Local(local)
                };
                self.bind(&function.name.text, decl, storage);
                let code = self.fresh(&format!("fn_{id}_"));
                functions.push((function, code));
            }
        }
        for (function, code) in &functions {
            let make = self.make_function_value(function, code, key(function.name.span));
            let place = self.place(key(function.name.span));
            out.line(format!("{place} = {make};"));
        }

        let mut rest = statements;
        while !rest.is_empty() {
            let (count, written) = self.straight_lines(rest, out, &early);
            let (now, later) = rest.split_at(count.max(1));
            if !written {
                now.iter().for_each(|stmt| self.statement_with(stmt, out, &early));
            }
            rest = later;
        }
        for (function, code) in functions {
            self.function(function, code);
        }
    }

    pub(super) fn statement(&mut self, stmt: &Stmt, out: &mut Code) {
        self.statement_with(stmt, out, &HashMap::new());
    }

    pub(super) fn statement_with(&mut self, stmt: &Stmt, out: &mut Code, early: &HashMap<DeclId, String>) {
        match &stmt.kind {
            StmtKind::Let { name, value, can_change, kind, maybe } => {
                // A value that might also be held somewhere else: read from
                // a name, or given back by a call (`sort(xs)` gives back xs).
                // Only values made right here are certainly new.
                let shared = !certainly_new(value);
                // A list or dictionary written out here is new, but what's
                // inside it may be held elsewhere.
                let literal = matches!(value.kind, ExprKind::List(_) | ExprKind::Dict(_));
                let stmt_value = value;
                let mut value = if literal { self.container(value, !*can_change) } else { self.expr(value) };
                if *can_change && literal {
                    // var of [a_let_list]: the let parts become copies that can change.
                    value.code = format!("rv_unlock_parts({})", value.code);
                } else if !*can_change && literal {
                    // Its parts are already copies where needed.
                    value.code = format!("rv_lock({})", value.code);
                } else if !*can_change {
                    let lock = lock_for(stmt_value, self.checked.operators);
                    value.code = format!("{lock}({})", value.code);
                } else if shared {
                    // var of a let list: a copy that can change.
                    value.code = format!("rv_unlocked({})", value.code);
                }
                let decl = key(name.span);
                if let Some(kind) = kind.as_ref().filter(|kind| kind.text != "any") {
                    let kind = format!("(RvFieldKind){}, {}", self.kind(Some(kind), *maybe), c::string(&name.text));
                    value.code = format!("rv_keeps_kind({}, {kind}, {})", value.code, self.rw(name.span));
                    self.keeps.insert(decl, kind);
                }
                if self.scopes.len() == 1 && self.depth() == 0 {
                    let global = format!("g_{}{}", self.tag, c::ident(&name.text));
                    self.globals.push(format!("static RV {global};"));
                    out.line(format!("{global} = {};", value.code));
                    self.bind(&name.text, decl, Storage::Global(global));
                } else if let Some(cell) = early.get(&decl) {
                    out.line(format!("*{cell} = {};", value.code));
                    self.bind(&name.text, decl, Storage::Cell(cell.clone()));
                } else if let Some(local) = self.ready.remove(&decl) {
                    out.line(format!("{local} = {};", value.code));
                    self.bind(&name.text, decl, Storage::Local(local));
                } else {
                    let local = self.fresh(&format!("v_{}_", c::ident(&name.text)));
                    out.line(format!("RV {local} = {};", value.code));
                    self.note_type(decl, &local, out);
                    self.bind(&name.text, decl, Storage::Local(local));
                }
            }
            StmtKind::Assign { target, op, value } => self.assign(target, *op, value, out),
            StmtKind::If { condition, body, else_body } => {
                let condition = self.expr(condition);
                out.open(format!("if (rv_truthy({})) {{", condition.code));
                self.block(body, out, |_, _| {});
                match else_body {
                    Some(else_body) => {
                        out.indent -= 1;
                        out.open("} else {");
                        self.block(else_body, out, |_, _| {});
                        out.close("}");
                    }
                    None => out.close("}"),
                }
            }
            StmtKind::While { condition, body } => {
                let looks = self.look_ahead(stmt, out);
                self.loop_or_two(body, out, |gen, out| gen.while_loop(condition, body, out));
                self.forget_looks(looks, out);
            }
            StmtKind::For { name, items, body } => {
                let looks = self.look_ahead(stmt, out);
                self.loop_or_two(body, out, |gen, out| gen.for_loop(name, items, body, out));
                self.forget_looks(looks, out);
            }
            StmtKind::Match { subject, arms } => self.match_statement(subject, arms, stmt.span, out),
            StmtKind::Section { .. } => unreachable!("sections are lowered to functions first"),
            StmtKind::Test { .. } | StmtKind::TryPromises { .. } if !self.writes_tests() => {}
            StmtKind::Test { name, body, .. } => {
                // Only under `rove test`; a failed expect jumps back here.
                out.open(format!("if (rv_testing && rv_test_begin({})) {{", c::string(name)));
                out.open("if (setjmp(rv_test_jump) == 0) {");
                self.block(body, out, |_, _| {});
                out.line("rv_test_pass();");
                out.close("}");
                out.close("}");
            }
            StmtKind::Expect { condition } => self.expect(condition, stmt.span, out),
            StmtKind::Promise { needs, function, condition } => {
                self.promise(*needs, function, condition, stmt.span, out)
            }
            StmtKind::TryPromises { function, params, promises } => {
                let why = rove_checker::why_not_try(self.program, &function.text);
                let value = self.read_name(&function.text, function.span).code;
                out.line(format!(
                    "if (rv_testing) rv_try_promises({}, {value}, {}, {}, {promises}, {}, {});",
                    c::string(&function.text),
                    params.len(),
                    c::string(&params.join(", ")),
                    why.map_or("NULL".into(), |why| c::string(&why)),
                    self.rw(function.span)
                ));
            }
            StmtKind::Pretend { .. } if !self.writes_tests() => {}
            StmtKind::Pretend { target, stand_in, .. } => {
                let callee = &self.checked.pretended[&key(stmt.span)];
                let slot = self.stand_ins.iter().position(|c| c == callee).expect("the checker listed it");
                let value = self.read_name(&stand_in.text, stand_in.span).code;
                out.line(format!("rv_start_pretending({slot}, {}, {value});", c::string(&target.text)));
            }
            StmtKind::Type(_) => {}     // described once, at the top of the file
            StmtKind::Function(_) => {} // made at the top of its block
            StmtKind::Return { value } => {
                let value = match value {
                    Some(value) => self.expr(value).code,
                    None => "rv_nothing()".into(),
                };
                let given = self.contexts.last().unwrap().gives.plainly("_r");
                out.line(format!("{{ RV _r = {value}; {} return {given}; }}", self.leave()));
            }
            StmtKind::Use { .. } => {} // libraries start before the file that uses them
            StmtKind::UseC { .. } | StmtKind::CFunction(_) => {} // written at the top of the C file
            StmtKind::Break => out.line("break;"),
            StmtKind::Continue => out.line("continue;"),
            StmtKind::Using { body, .. } => {
                // The resolver already applied it to every call it covers.
                if let Some(body) = body {
                    out.open("{");
                    self.block(body, out, |_, _| {});
                    out.close("}");
                }
            }
            StmtKind::Expr(expr) => {
                let unseen = self.checked.result_unseen(expr);
                let waits = waits(expr);
                let maps = self.checked.maps(expr);
                let w = self.rw(expr.span);
                let expr = self.expr(expr);
                if waits {
                    out.line(format!("rv_await_line({}, {w});", expr.code));
                } else if maps {
                    out.line(format!("rv_heard_each({}, {w});", expr.code));
                } else if unseen {
                    out.line(format!("rv_heard({}, {w});", expr.code));
                } else {
                    out.line(format!("(void)({});", expr.code));
                }
            }
        }
    }

    /// The kind of value a field of a `type` or a key of a `dict` holds, with
    /// what is in a list too: only `Message.from(value)` looks at that.
    fn field_kind(&self, kind: Option<&Name>, or_nothing: bool) -> String {
        match kind.and_then(|k| list_of(&k.text)) {
            Some(of) => {
                let unit = kind.and_then(|k| self.checked.kind_units.get(&key(k.span)).copied());
                format!("{{RVK_LIST, NULL, {or_nothing}, NULL, &(const RvFieldKind){}}}", self.kind_from(Some(of), unit, false))
            }
            None => self.kind(kind, or_nothing),
        }
    }

    /// The kind of value a field or a parameter says it holds.
    pub(super) fn kind(&self, kind: Option<&Name>, or_nothing: bool) -> String {
        let unit = kind.and_then(|k| self.checked.kind_units.get(&key(k.span)).copied());
        self.kind_from(kind.map(|k| k.text.as_str()), unit, or_nothing)
    }

    /// `unit`: the library a type comes from, or this file.
    pub(super) fn kind_from(&self, kind: Option<&str>, unit: Option<usize>, or_nothing: bool) -> String {
        if let Some(words) = kind.and_then(kind_words) {
            // Each ends in a zero, and so does the whole list.
            let words: String = words.iter().map(|word| format!("{} \"\\0\" ", c::string(word))).collect();
            return format!("{{RVK_TEXT, NULL, {or_nothing}, {}}}", words.trim_end());
        }
        let (tag, made_from) = match kind.unwrap_or("any") {
            // What's in it is looked at where that's used, not each time.
            kind if list_of(kind).is_some() => ("LIST", None),
            "number" => ("NUMBER", None),
            "text" => ("TEXT", None),
            "bool" => ("BOOL", None),
            "list" => ("LIST", None),
            "dict" => ("DICT", None),
            "function" => ("FUNCTION", None),
            "any" => ("ANY", None),
            other => {
                let name = other.split_once('.').map_or(other, |(_, name)| name);
                let tag = unit.map_or(&self.tag, |unit| &self.tags[unit]);
                ("TYPE", Some(format!("&T_{tag}{}", c::ident(name))))
            }
        };
        let maybe = if or_nothing { ", true" } else { "" };
        format!("{{RVK_{tag}, {}{maybe}}}", made_from.unwrap_or("NULL".into()))
    }

    pub(super) fn assign(&mut self, target: &Expr, op: AssignOp, value_expr: &Expr, out: &mut Code) {
        let value = self.expr(value_expr);
        let w = self.rw(target.span);
        let combine = |place: &str, value: &str| match op {
            AssignOp::Set => value.to_string(),
            AssignOp::Add => format!("rv_add({place}, {value}, {w})"),
            AssignOp::Subtract => format!("rv_sub({place}, {value}, {w})"),
            AssignOp::Multiply => format!("rv_mul({place}, {value}, {w})"),
            AssignOp::Divide => format!("rv_div({place}, {value}, {w})"),
        };
        match &target.kind {
            ExprKind::Name(name) => {
                let decl = self.lookup(name).expect("the checker makes sure assigned names exist");
                let place = self.place(decl);
                if op == AssignOp::Set {
                    let new = match self.keeps.get(&decl) {
                        Some(kind) => format!("rv_keeps_kind({}, {kind}, {w})", value.code),
                        None => value.code,
                    };
                    out.line(format!("{place} = {new};"));
                } else if op == AssignOp::Add {
                    let total = self.running_total(name, op, value_expr, out);
                    out.open("{");
                    out.line(format!("RV _v = {};", value.code));
                    out.line(format!("rv_add_to(&{place}, _v, {w});"));
                    out.close("}");
                    if total {
                        out.close("}");
                    }
                } else {
                    let total = self.running_total(name, op, value_expr, out);
                    out.open("{");
                    out.line(format!("RV _v = {};", value.code));
                    out.line(format!("{place} = {};", combine(&place, "_v")));
                    out.close("}");
                    if total {
                        out.close("}");
                    }
                }
                if let Some(kind) = self.keeps.get(&decl).filter(|_| op != AssignOp::Set) {
                    out.line(format!("rv_keeps_kind({place}, {kind}, {w});"));
                }
            }
            ExprKind::Index { target: items, index } => {
                out.open("{");
                out.line(format!("RV _v = {};", value.code));
                let items = self.expr(items);
                out.line(format!("RV _items = {};", items.code));
                let index = self.expr(index);
                out.line(format!("RV _at = {};", index.code));
                let current = format!("rv_index(_items, _at, {})", self.rw(target.span));
                out.line(format!(
                    "rv_set_index(_items, _at, {}, {});",
                    combine(&current, "_v"),
                    self.rw(target.span)
                ));
                out.close("}");
            }
            ExprKind::Field { target: record, name } => {
                out.open("{");
                out.line(format!("RV _v = {};", value.code));
                let code = self.expr(record).code;
                out.line(format!("RV _rec = {code};"));
                let current = self.read_field(record, "_rec", name);
                out.line(self.set_field(record, name, &combine(&current, "_v")));
                out.close("}");
            }
            _ => unreachable!("the checker only allows names, positions and fields on the left of ="),
        }
    }

    /// Each case is tried in turn; the first that fits (and whose `if`
    /// holds) runs, then the match is over.
    pub(super) fn match_statement(&mut self, subject: &Expr, arms: &[MatchArm], span: Span, out: &mut Code) {
        let value = self.expr(subject);
        let subj = self.fresh("_m");
        let done = self.fresh("match_done");
        out.open("{");
        out.line(format!("RV {subj} = {};", value.code));
        for arm in arms {
            let mut binds = Vec::new();
            let test = self.pattern_test(&arm.pattern, &subj, &mut binds);
            out.open(format!("if ({test}) {{"));
            self.scopes.push(HashMap::new());
            for (name, code) in binds {
                let decl = key(name.span);
                let id = c::ident(&name.text);
                if self.captures.captured.contains(&decl) {
                    let cell = self.fresh(&format!("c_{id}_"));
                    out.line(format!("RV *{cell} = rv_cell({code});"));
                    self.bind(&name.text, decl, Storage::Cell(cell));
                } else {
                    let local = self.fresh(&format!("v_{id}_"));
                    out.line(format!("RV {local} = {code};"));
                    self.note_type(decl, &local, out);
                    self.bind(&name.text, decl, Storage::Local(local));
                }
            }
            let guard = arm.guard.as_ref().map(|g| self.expr(g).code);
            if let Some(guard) = &guard {
                out.open(format!("if (rv_truthy({guard})) {{"));
            }
            self.block_in_scope(&arm.body, out);
            out.line(format!("goto {done};"));
            if guard.is_some() {
                out.close("}");
            }
            self.scopes.pop();
            out.close("}");
        }
        let w = self.rw_len(span, 5);
        out.line(format!("rv_no_match({subj}, {w});"));
        out.close("}");
        out.line(format!("{done}:;"));
    }

    /// The C test for whether `pattern` fits the value in `at`, and the
    /// names it holds values in, with the C for each value.
    pub(super) fn pattern_test<'p>(
        &mut self,
        pattern: &'p Pattern,
        at: &str,
        binds: &mut Vec<(&'p Name, String)>,
    ) -> String {
        match &pattern.kind {
            PatternKind::Anything => "1".into(),
            PatternKind::Bind(name) => {
                binds.push((name, at.to_string()));
                "1".into()
            }
            PatternKind::Value(value) => format!("rv_equal({at}, {})", self.expr(value).code),
            PatternKind::Range(low, high) => {
                format!("rv_in_range({at}, {}, {})", self.expr(low).code, self.expr(high).code)
            }
            PatternKind::List { items, rest } => {
                let n = items.len();
                let size = if rest.is_some() { format!(">= {n}") } else { format!("== {n}") };
                let mut tests = vec![format!("{at}.kind == RV_LIST"), format!("{at}.as.l->len {size}")];
                for (i, item) in items.iter().enumerate() {
                    tests.push(self.pattern_test(item, &format!("rv_item({at}.as.l, {i})"), binds));
                }
                if let Some(Some(name)) = rest {
                    binds.push((name, format!("rv_list_rest({at}, {n})")));
                }
                format!("({})", tests.join(" && "))
            }
            PatternKind::Record { type_name, fields, .. }
                if !self.checked.patterns.contains_key(&key(pattern.span)) =>
            {
                // ok(v) or err(e): a result, and the pattern for what it holds.
                let ok = type_name.text == "ok";
                let inner = self.pattern_test(&fields[0].1, &format!("{at}.as.res->value"), binds);
                format!("(rv_is_result({at}, {}) && {inner})", u8::from(ok))
            }
            PatternKind::Record { fields, .. } => {
                let callee = self.checked.patterns[&key(pattern.span)].clone();
                let (c_type, info) = self.type_c_name(&callee);
                let mut tests = vec![format!("rv_is_type({at}, &{c_type})")];
                for (field, inner) in fields {
                    let i = info.fields.iter().position(|f| f.name == field.text).expect("checked");
                    tests.push(self.pattern_test(inner, &format!("{at}.as.r->fields[{i}]"), binds));
                }
                format!("({})", tests.join(" && "))
            }
            PatternKind::Either(options) => {
                let tests: Vec<String> = options.iter().map(|o| self.pattern_test(o, at, binds)).collect();
                format!("({})", tests.join(" || "))
            }
        }
    }

    /// The C name of a type's description, and what the checker knows of it.
    pub(super) fn type_c_name(&self, callee: &Callee) -> (String, TypeInfo) {
        let info = self.checked.type_info(callee).expect("checked").clone();
        let c_name = match callee {
            Callee::Type(_) => format!("T_{}{}", self.tag, c::ident(&info.name)),
            Callee::ModuleType { unit, name } => format!("T_{}{}", self.tags[*unit], c::ident(name)),
            _ => unreachable!(),
        };
        (c_name, info)
    }

    /// Writes a loop, and once more for packed lists when that's quicker.
    fn loop_or_two(&mut self, body: &[Stmt], out: &mut Code, write: impl Fn(&mut Self, &mut Code)) {
        if !self.has_total(body) {
            return write(self, out);
        }
        let mut quick = Code { indent: out.indent + 1, ..Code::default() };
        self.packed = Some(Vec::new());
        write(self, &mut quick);
        let views = self.packed.take().unwrap_or_default();
        if views.is_empty() {
            return write(self, out);
        }
        let test: Vec<String> = views.iter().map(|view| format!("{view}.packed")).collect();
        out.open(format!("if ({}) {{", test.join(" && ")));
        out.text.push_str(&quick.text);
        out.close("}");
        out.open("else {");
        write(self, out);
        out.close("}");
    }

    fn while_loop(&mut self, condition: &Expr, body: &[Stmt], out: &mut Code) {
        // The condition is worked out inside the loop, so it can use
        // statement expressions freely.
        out.open("for (;;) {");
        let condition = self.expr(condition);
        out.line(format!("if (!rv_truthy({})) break;", condition.code));
        if self.tests == Tests::Keep && self.program.has_promises() {
            out.line("rv_still_trying();");
        }
        self.block(body, out, |_, _| {});
        out.close("}");
    }

    pub(super) fn for_loop(&mut self, name: &Name, items: &Expr, body: &[Stmt], out: &mut Code) {
        let decl = key(name.span);
        let captured = self.captures.captured.contains(&decl);
        let id = c::ident(&name.text);
        let bind_item = |gen: &mut Self, out: &mut Code, item: &str| {
            if captured {
                let cell = gen.fresh(&format!("c_{id}_"));
                out.line(format!("RV *{cell} = rv_cell({item});"));
                gen.bind(&name.text, decl, Storage::Cell(cell));
            } else {
                let local = gen.fresh(&format!("v_{id}_"));
                out.line(format!("RV {local} = {item};"));
                gen.note_type(decl, &local, out);
                gen.bind(&name.text, decl, Storage::Local(local));
            }
        };

        out.open("{");
        if let ExprKind::Range { start, end } = &items.kind {
            // Count without making a list.
            let start = self.expr(start);
            out.line(format!("RV _start = {};", start.code));
            let end = self.expr(end);
            out.line("int64_t _k, _step;");
            out.line(format!(
                "uint64_t _n = rv_range_count(_start, {}, {}, &_k, &_step);",
                end.code,
                self.rw_len(items.span, 3)
            ));
            out.open("for (; _n > 0; _n--, _k = (int64_t)((uint64_t)_k + (uint64_t)_step)) {");
            self.block(body, out, |gen, out| bind_item(gen, out, "rv_whole(_k)"));
        } else {
            let items_code = self.expr(items);
            if let Some(path) = file_lines(&items_code.code) {
                // A piece of the file at a time, without making a list.
                let lines = self.fresh("_lines");
                let line = self.fresh("_line");
                out.line(format!(
                    "__attribute__((cleanup(rv_lines_close))) RvLines *{lines} = rv_lines_open({path};"
                ));
                out.line(format!("RV {line};"));
                out.open(format!("while (rv_lines_next({lines}, &{line})) {{"));
                self.block(body, out, |gen, out| bind_item(gen, out, &line));
            } else {
                let list = self.fresh("_list");
                let i = self.fresh("_i");
                out.line(format!("RvList *{list} = rv_iterate({}, {});", items_code.code, self.rw(items.span)));
                out.open(format!("for (int64_t {i} = 0; {i} < {list}->len; {i}++) {{"));
                let item = format!("rv_item({list}, {i})");
                self.block(body, out, |gen, out| bind_item(gen, out, &item));
            }
        }
        out.close("}");
        out.close("}");
    }
}

/// What comes after `rv_files_lines(` when a loop walks straight through a
/// file's lines, as in `for line in files.lines(path)`. A call is always
/// written as a call, so nothing can come after its last bracket.
fn file_lines(items: &str) -> Option<&str> {
    items.strip_prefix("rv_files_lines(")
}
