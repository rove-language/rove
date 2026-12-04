//! Turning functions into C: named functions, functions with no name and
//! the cells they take along, and settings.

use super::*;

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
        self.contexts.push(Context { captures: self.captures.of(id).to_vec(), section: section.clone() });
        self.scopes.push(HashMap::new());
        let mut body = Code { indent: 1, ..Code::default() };
        body.line("(void)self; (void)argc; (void)argv; (void)settings;");
        body.line(format!("rv_enter({}, {});", self.rw(function.name.span), c::string(&function.name.text)));
        if let Some(record) = &section {
            body.line(format!("rv_section_enter(&{record});"));
        }
        self.params(&function.params, &mut body);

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
        body.line("return rv_nothing();");
        self.scopes.pop();
        self.contexts.pop();
        self.emit_function(&code, &function.name.text, body);
    }

    pub(super) fn params(&mut self, params: &[Param], out: &mut Code) {
        for (i, param) in params.iter().enumerate() {
            let value = match &param.default {
                Some(default) => {
                    let default = self.expr(default);
                    format!("argc > {i} ? argv[{i}] : {}", default.code)
                }
                None => format!("argv[{i}]"),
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
                self.bind(&param.name.text, decl, Storage::Local(local));
            }
        }
    }

    /// `expect condition`. For a comparison, a failure shows both sides.
    pub(super) fn expect(&mut self, condition: &Expr, span: Span, out: &mut Code) {
        let shown = rove_reader::show::show_expr(condition);
        let shown = shown.strip_prefix('(').and_then(|t| t.strip_suffix(')')).unwrap_or(&shown).to_string();
        let w = self.rw_len(span, 6);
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
                "if (!rv_truthy({compare})) rv_expect_compare_failed({}, {}, _l, {}, _r, {w});",
                c::string(&shown),
                side(left),
                side(right)
            ));
        } else {
            let value = self.expr(condition);
            out.line(format!("RV _v = {};", value.code));
            out.line(format!("rv_expect_check({}, _v, {w});", c::string(&shown)));
        }
        out.close("}");
    }

    /// The C that ends a function: a section also stops its clock.
    pub(super) fn leave(&self) -> String {
        match self.contexts.last().and_then(|c| c.section.as_ref()) {
            Some(record) => format!("rv_section_leave(&{record}); rv_leave();"),
            None => "rv_leave();".into(),
        }
    }

    pub(super) fn emit_function(&mut self, code: &str, rove_name: &str, body: Code) {
        let signature = format!("static RV {code}(RvFunc *self, int argc, RV *argv, const RV *settings)");
        self.prototypes.push(format!("{signature};"));
        self.functions.push(format!("/* fn {rove_name} */\n{signature} {{\n{}}}\n", body.text));
    }

    pub(super) fn lambda(&mut self, params: &[Param], body: &Expr, span: Span) -> CExpr {
        let id = key(span);
        let code = self.fresh("lambda_");
        self.contexts.push(Context { captures: self.captures.of(id).to_vec(), section: None });
        self.scopes.push(HashMap::new());
        let mut out = Code { indent: 1, ..Code::default() };
        out.line("(void)self; (void)argc; (void)argv; (void)settings;");
        out.line(format!("rv_enter({}, \"fn\");", self.rw_len(span, 2)));
        self.params(params, &mut out);
        let value = self.expr(body);
        out.line(format!("RV _r = {};", value.code));
        out.line("rv_leave();");
        out.line("return _r;");
        self.scopes.pop();
        self.contexts.pop();
        self.emit_function(&code, "fn", out);

        let names: Vec<&str> = params.iter().map(|p| p.name.text.as_str()).collect();
        let required = params.iter().filter(|p| p.default.is_none()).count();
        CExpr::complex(self.closure(&code, "fn", &names, required, id))
    }
}
