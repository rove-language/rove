//! Turning functions into C: named functions, functions with no name and
//! the cells they take along, and settings.

use super::*;

/// Which kind of line a condition is on: what to call when it isn't true.
pub(super) struct Failing {
    compare: &'static str,
    check: &'static str,
    /// Values handed over before the condition's text, and after the rest.
    lead: String,
    tail: String,
}

impl<'a> Gen<'a> {
    /// The C expression that makes a function value: the code, plus the
    /// cells it captures.
    pub(super) fn make_function_value(&mut self, function: &Function, code: &str, id: FnId) -> String {
        let params: Vec<&str> = function.params.iter().map(|p| p.name.text.as_str()).collect();
        let required = function.params.iter().filter(|p| p.default.is_none()).count();
        self.closure(code, &function.name.text, &params, required, id)
    }

    pub(super) fn closure(
        &mut self,
        code: &str,
        name: &str,
        params: &[&str],
        required: usize,
        id: FnId,
    ) -> String {
        let cells: Vec<String> = self.captures.of(id).iter().map(|decl| self.cell_pointer(*decl)).collect();
        let cells_code =
            if cells.is_empty() { "NULL".to_string() } else { format!("(RV *[]){{{}}}", cells.join(", ")) };
        format!(
            "rv_closure({code}, {}, {}, {}, {required}, {}, {cells_code})",
            c::string(name),
            c::string(&params.join(", ")),
            params.len(),
            cells.len()
        )
    }

    pub(super) fn function(&mut self, function: &Function, code: String) {
        let id = key(function.name.span);
        let section = function.name.text.starts_with('<').then(|| {
            let record = self.fresh("SEC_");
            self.type_defs.push(format!(
                "static RvSection {record} = {{{}, {}, {}, 0, 0, 0, 0, false, NULL}};",
                c::string(&function.name.text),
                self.file_id,
                function.name.span.line
            ));
            record
        });
        let plain = self.plain.get(&id).cloned();
        let tasks = rove_checker::starts_tasks(&function.body);
        let gives = plain.as_ref().map_or(Holds::Anything, |p| p.gives);
        self.contexts.push(Context { captures: self.captures.of(id).to_vec(), section: section.clone(), gives, tasks, promises: promises_of(function) });
        self.scopes.push(HashMap::new());
        let mut body = Code { indent: 1, ..Code::default() };
        if plain.is_none() {
            body.line("(void)self; (void)argc; (void)argv; (void)settings;");
        }
        body.line(format!("int _depth = rv_enter({}, {});", self.rw(function.name.span), c::string(&function.name.text)));
        if tasks {
            body.line("int64_t _tasks = rv_task_mark();");
        }
        if let Some(record) = &section {
            body.line(format!("rv_section_enter(&{record});"));
        }
        if function.needs_line() {
            body.line("RvWhere _from = rv_take_call();");
        }
        self.params(&function.params, plain.as_ref(), &mut body);
        let from = if function.needs_line() { "_from" } else { "rv_take_call()" };
        // Plain numbers are sure to be what it takes.
        for param in function.params.iter().filter(|p| p.checks() && plain.is_none()) {
            let place = self.place(key(param.name.span));
            let kind = self.kind(param.kind.as_ref(), param.or_nothing());
            body.line(format!(
                "if (!rv_fits_kind({place}, (RvFieldKind){kind})) rv_wrong_kind({}, {}, (RvFieldKind){kind}, {place}, {from}, {});",
                c::string(&function.name.text),
                c::string(&param.name.text),
                self.rw(param.name.span)
            ));
        }

        if self.contexts.len() == 2 && self.scopes.len() == 2 {
            let unit = (self.file_id + 1 < self.tags.len()).then_some(self.file_id);
            if let Some(slot) = stand_ins::of_function(&self.stand_ins, id, unit, &function.name.text) {
                let n = function.params.len();
                let values: Vec<String> =
                    function.params.iter().map(|p| self.place(key(p.name.span))).collect();
                let argv = if n == 0 { "NULL".to_string() } else { format!("(RV[]){{{}}}", values.join(", ")) };
                body.line(format!(
                    "if (rv_pretends({slot})) {{ RV _r = rv_stand_in({slot}, {n}, {argv}, '-', {}); {} return _r; }}",
                    self.rw(function.name.span),
                    self.leave()
                ));
            }
        }

        if !function.settings.is_empty() {
            let defaults: Vec<String> = function
                .settings
                .iter()
                .map(|s| match &s.kind {
                    DeclaredKind::Choice { default, .. } => self.literal(&default.text),
                    DeclaredKind::Number { default } => self.expr(default).code,
                    DeclaredKind::Text { default } => self.literal(default),
                })
                .collect();
            body.line(format!("const RV *S = settings ? settings : (RV[]){{{}}};", defaults.join(", ")));
            let decl = settings_decl(function);
            let cell = if self.captures.captured.contains(&decl) {
                let cell = self.fresh("c_settings_");
                body.line(format!("RV *{cell} = rv_cell(rv_list_of({}, S));", function.settings.len()));
                Some(cell)
            } else {
                None
            };
            self.bind("settings", decl, Storage::Settings { owner: id, cell });
        }

        self.block_in_scope(&function.body, &mut body);
        body.line(self.leave());
        body.line(if gives.plain() { "return 0;" } else { "return rv_nothing();" });
        self.scopes.pop();
        self.contexts.pop();
        match plain {
            Some(plain) => self.emit_plain(&code, &function.name.text, &plain, body),
            None => self.emit_function(&code, &function.name.text, body),
        }
    }

    pub(super) fn params(&mut self, params: &[Param], plain: Option<&Plain>, out: &mut Code) {
        for (i, param) in params.iter().enumerate() {
            let value = match &param.default {
                Some(default) => {
                    let default = self.expr(default);
                    format!("argc > {i} && argv[{i}].kind != RV_UNSET ? argv[{i}] : {}", default.code)
                }
                None => match plain {
                    Some(plain) => plain.params[i].as_value(&format!("a{i}")),
                    None => format!("argv[{i}]"),
                },
            };
            let decl = key(param.name.span);
            let id = c::ident(&param.name.text);
            if self.captures.captured.contains(&decl) {
                let cell = self.fresh(&format!("c_{id}_"));
                out.line(format!("RV *{cell} = rv_cell({value});"));
                self.bind(&param.name.text, decl, Storage::Cell(cell));
            } else {
                let local = self.fresh(&format!("v_{id}_"));
                out.line(format!("RV {local} = {value};"));
                self.note_type(decl, &local, out);
                self.bind(&param.name.text, decl, Storage::Local(local));
            }
        }
    }

    /// `expect condition`. For a comparison, a failure shows both sides.
    pub(super) fn expect(&mut self, condition: &Expr, span: Span, out: &mut Code) {
        let failing = Failing {
            compare: "rv_expect_compare_failed",
            check: "rv_expect_check",
            lead: String::new(),
            tail: self.rw_len(span, 6),
        };
        out.line("rv_expects++;");
        self.condition(condition, failing, out);
    }

    /// The end of a test. One that never got to an `expect` tested nothing.
    pub(super) fn test_end(&mut self, body: &[Stmt], out: &mut Code) {
        if let Some(at) = first_expect(body) {
            out.line(format!("rv_test_expected({});", self.rw_len(at, 6)));
        }
        out.line("rv_test_pass();");
    }

    /// A `needs` or `promises` line. The report about a `needs` points at
    /// the call, which `_from` holds.
    pub(super) fn promise(&mut self, needs: bool, function: &str, condition: &Expr, span: Span, out: &mut Code) {
        let from = if needs { "_from" } else { "RV_NOWHERE" };
        let failing = Failing {
            compare: "rv_promise_compare_failed",
            check: "rv_promise_check",
            lead: format!("{needs}, {}, ", c::string(function)),
            tail: format!("{from}, {}", self.rw_len(span, if needs { 5 } else { 8 })),
        };
        self.condition(condition, failing, out);
    }

    fn condition(&mut self, condition: &Expr, failing: Failing, out: &mut Code) {
        let Failing { compare: compare_failed, check, lead, tail } = failing;
        let shown = rove_reader::show::show_expr(condition);
        let shown = shown.strip_prefix('(').and_then(|t| t.strip_suffix(')')).unwrap_or(&shown).to_string();
        let comparison = matches!(
            &condition.kind,
            ExprKind::Binary {
                op: BinaryOp::Equal
                    | BinaryOp::NotEqual
                    | BinaryOp::Less
                    | BinaryOp::LessOrEqual
                    | BinaryOp::Greater
                    | BinaryOp::GreaterOrEqual,
                ..
            }
        );
        out.open("{");
        if let (true, ExprKind::Binary { op, left, right }) = (comparison, &condition.kind) {
            let function = match op {
                BinaryOp::Equal => "rv_eq",
                BinaryOp::NotEqual => "rv_not_eq",
                BinaryOp::Less => "rv_less",
                BinaryOp::LessOrEqual => "rv_less_eq",
                BinaryOp::Greater => "rv_greater",
                _ => "rv_greater_eq",
            };
            let compare = if matches!(op, BinaryOp::Equal | BinaryOp::NotEqual) {
                format!("{function}(_l, _r)")
            } else {
                format!("{function}(_l, _r, {})", self.rw(condition.span))
            };
            let left_code = self.expr(left);
            out.line(format!("RV _l = {};", left_code.code));
            let right_code = self.expr(right);
            out.line(format!("RV _r = {};", right_code.code));
            // A value written out explains itself; anything else is shown.
            let side = |e: &Expr| {
                let plain = matches!(
                    &e.kind,
                    ExprKind::Whole(_)
                        | ExprKind::Decimal(_)
                        | ExprKind::Text(_)
                        | ExprKind::Bool(_)
                        | ExprKind::Nothing
                ) || matches!(&e.kind, ExprKind::Unary { op: UnaryOp::Negative, operand } if matches!(operand.kind, ExprKind::Whole(_) | ExprKind::Decimal(_)));
                if plain {
                    "NULL".to_string()
                } else {
                    c::string(&rove_reader::show::show_expr(e))
                }
            };
            out.line(format!(
                "if (!rv_truthy({compare})) {compare_failed}({lead}{}, {}, _l, {}, _r, {tail});",
                c::string(&shown),
                side(left),
                side(right)
            ));
        } else {
            let value = self.expr(condition);
            out.line(format!("RV _v = {};", value.code));
            out.line(format!("{check}({lead}{}, _v, {tail});", c::string(&shown)));
        }
        out.close("}");
    }

    /// The C that ends a function: one that starts tasks waits for them, and
    /// a section stops its clock.
    pub(super) fn leave(&self) -> String {
        let context = self.contexts.last().unwrap();
        let wait = if context.tasks { "rv_tasks_end(_tasks); " } else { "" };
        match &context.section {
            Some(record) => format!("{wait}rv_section_leave(&{record}); rv_leave(_depth);"),
            None => format!("{wait}rv_leave(_depth);"),
        }
    }

    pub(super) fn emit_function(&mut self, code: &str, rove_name: &str, body: Code) {
        let signature = format!("static RV {code}(RvFunc *self, int argc, RV *argv, const RV *settings)");
        self.prototypes.push(format!("{signature};"));
        self.functions.push(format!("/* fn {rove_name} */\n{signature} {{\n{}}}\n", body.text));
    }

    /// A function that takes and gives back plain C numbers, `fw_name`, and
    /// the way in that every function has, for the value that holds it.
    fn emit_plain(&mut self, code: &str, rove_name: &str, plain: &Plain, body: Code) {
        let name = plain_name(code);
        let params: Vec<String> =
            plain.params.iter().enumerate().map(|(i, p)| format!("{} a{i}", p.c_type())).collect();
        let params = if params.is_empty() { "void".to_string() } else { params.join(", ") };
        let signature = format!("static {} {name}({params})", plain.gives.c_type());
        self.prototypes.push(format!("{signature};"));
        self.functions.push(format!("/* fn {rove_name} */\n{signature} {{\n{}}}\n", body.text));

        let values: Vec<String> =
            plain.params.iter().enumerate().map(|(i, p)| p.plainly(&format!("argv[{i}]"))).collect();
        let mut way_in = Code { indent: 1, ..Code::default() };
        way_in.line("(void)self; (void)argc; (void)argv; (void)settings;");
        way_in.line(format!("return {};", plain.gives.as_value(&format!("{name}({})", values.join(", ")))));
        self.emit_function(code, rove_name, way_in);
    }

    pub(super) fn lambda(&mut self, params: &[Param], body: &Expr, span: Span) -> CExpr {
        let id = key(span);
        let code = self.fresh("lambda_");
        self.contexts.push(Context { captures: self.captures.of(id).to_vec(), section: None, gives: Holds::Anything, tasks: false, promises: None });
        self.scopes.push(HashMap::new());
        let mut out = Code { indent: 1, ..Code::default() };
        out.line("(void)self; (void)argc; (void)argv; (void)settings;");
        out.line(format!("int _depth = rv_enter({}, \"fn\");", self.rw_len(span, 2)));
        self.params(params, None, &mut out);
        let value = self.expr(body);
        out.line(format!("RV _r = {};", value.code));
        out.line("rv_leave(_depth);");
        out.line("return _r;");
        self.scopes.pop();
        self.contexts.pop();
        self.emit_function(&code, "fn", out);

        let names: Vec<&str> = params.iter().map(|p| p.name.text.as_str()).collect();
        let required = params.iter().filter(|p| p.default.is_none()).count();
        CExpr::complex(self.closure(&code, "fn", &names, required, id))
    }
}

/// The C name of a function written with plain numbers: `fw_x` for `fn_x`.
pub(super) fn plain_name(code: &str) -> String {
    code.replacen("fn_", "fw_", 1)
}

/// Where the first `expect` in a test is, if it has one.
pub(crate) fn first_expect(body: &[Stmt]) -> Option<Span> {
    body.iter().find_map(|stmt| match stmt.kind {
        StmtKind::Expect { .. } => Some(stmt.span),
        _ => rove_reader::lower::blocks(stmt).into_iter().find_map(|block| first_expect(block)),
    })
}
