//! What the editor needs to know about one file: every name it defines,
//! and, for every name it mentions, what that name refers to.
//!
//! This only needs the file to *read* (parse) without mistakes, not to
//! pass the checker, so hover and go-to-definition keep working while a
//! program still has a type mistake in it. Names are matched up the same
//! way the checker does: the innermost block first, then the blocks around
//! it, then the top of the file, then Rove's built-ins.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rove_library::{Builtin, BuiltinModule};
use rove_reader::ast::{
    list_of,
    DeclaredKind, Expr, ExprKind, FieldDecl, Function, Name, Param, Pattern, PatternKind, Program, Setting,
    SettingDecl, Stmt, StmtKind, TextPart,
};
use rove_reader::Span;

/// Something a file defines.
#[derive(Debug, Clone)]
pub struct Def {
    pub name: String,
    /// Where the name is written.
    pub span: Span,
    pub kind: DefKind,
    /// The last line of its block (for a function or type), or its own line.
    pub end_line: usize,
    /// Defined at the top of the file, not inside a block.
    pub top: bool,
    /// The last line it can be used on: the end of the block it's in.
    pub visible_until: usize,
}

#[derive(Debug, Clone)]
pub enum DefKind {
    Function {
        params: Vec<String>,
        settings: Vec<SettingDecl>,
        /// Written with `server` in front.
        server: bool,
    },
    Type {
        /// Made with `dict`: its fields are a dictionary's keys.
        dict: bool,
        fields: Vec<FieldDecl>,
    },
    /// `let` (can_change false) or `var`.
    Value {
        can_change: bool,
    },
    /// A function's parameter; `function` is the function's name.
    Param {
        function: String,
    },
    /// `for name in ...`
    LoopValue,
    /// A name a `match` case holds a value in.
    MatchValue,
    /// `c fn name(...)`
    CFunction {
        params: Vec<(String, String)>,
        returns: Option<String>,
    },
    /// `<name>:`, a named part of the program.
    Section,
    /// `test "name":`
    Test,
}

/// The settings a tag can set: whose they are.
#[derive(Debug, Clone, PartialEq)]
pub enum Owner {
    Builtin(&'static Builtin),
    /// A function defined in this file.
    Def(usize),
    /// A function from a library written in Rove.
    Member {
        module: String,
        name: String,
    },
    /// `{value <digits: 1>}` in text, or `using text`.
    Format,
}

/// What a name in the file refers to.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// Something this file defines, by its place in [`Index::defs`].
    Def(usize),
    Builtin(&'static Builtin),
    /// A library from a `use` line.
    Module(String),
    /// `math.sqrt`, `robot.clamp`: something at the top of a library.
    Member {
        module: String,
        name: String,
    },
    /// A setting's name in a tag, or one of its choice words.
    Setting {
        owner: Owner,
        name: String,
    },
    /// `.add`, `.upper`: a method or field we can't pin down further.
    Method(String),
}

/// A mention of a name: where it is and what it refers to.
#[derive(Debug, Clone)]
pub struct Mention {
    pub span: Span,
    pub target: Target,
}

/// A library from a `use` line, read so its definitions can be shown.
pub struct Library {
    /// One that comes with Rove and has no .rv file, like `math`.
    pub builtin: Option<&'static BuiltinModule>,
    /// Where its .rv file is. Standard libraries are written to a
    /// temporary folder, so the editor can open them too.
    pub path: Option<PathBuf>,
    /// Its own index, for the definitions at its top.
    pub index: Option<Index>,
}

impl Library {
    pub fn top_def(&self, name: &str) -> Option<(&Index, &Def)> {
        let index = self.index.as_ref()?;
        index.defs.iter().find(|d| d.top && d.name == name).map(|d| (index, d))
    }
}

#[derive(Default)]
pub struct Index {
    pub defs: Vec<Def>,
    pub mentions: Vec<Mention>,
    /// The kinds that names say they hold, like `m: Message`, by where each
    /// name is made.
    pub says: HashMap<Span, String>,
    /// The libraries named in `use` lines, by name.
    pub uses: Vec<String>,
    /// The lines of the file, for doc comments and showing definitions.
    pub lines: Vec<String>,
}

impl Index {
    /// Index a file that has been read without mistakes.
    pub fn build(program: &Program, text: &str) -> Index {
        let mut walker = Walker {
            index: Index {
                lines: text.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect(),
                ..Default::default()
            },
            scopes: vec![HashMap::new()],
            ends: vec![usize::MAX],
            modules: Vec::new(),
            function: None,
        };
        for stmt in &program.statements {
            if let StmtKind::Use { module } = &stmt.kind {
                walker.modules.push(module.text.clone());
                walker.index.uses.push(module.text.clone());
                walker.mention(module.span, Target::Module(module.text.clone()));
            }
        }
        walker.hoist(&program.statements);
        walker.block(&program.statements, false);
        walker.index
    }

    /// What is at this line and column (both from 1), if anything.
    pub fn mention_at(&self, line: usize, col: usize) -> Option<&Mention> {
        self.mentions
            .iter()
            .filter(|m| m.span.line == line && m.span.col <= col && col <= m.span.col + m.span.len)
            // The closest start wins, so `math` and `sqrt` in `math.sqrt` stay apart.
            .max_by_key(|m| m.span.col)
    }

    /// The comment lines right above a definition, as its description.
    pub fn doc_comment(&self, line: usize) -> String {
        let mut out = Vec::new();
        let mut at = line.saturating_sub(1);
        while at >= 1 {
            let text = self.lines.get(at - 1).map(|l| l.trim()).unwrap_or("");
            match text.strip_prefix('#') {
                Some(comment) => out.push(comment.strip_prefix(' ').unwrap_or(comment).to_string()),
                None => break,
            }
            at -= 1;
        }
        out.reverse();
        out.join("\n")
    }

    /// What the function on this line needs and promises, as written.
    pub fn promises(&self, line: usize) -> Vec<&str> {
        let below = self.lines.iter().skip(line).map(|l| l.trim());
        below
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .take_while(|l| l.starts_with("needs ") || l.starts_with("promises "))
            .collect()
    }

    /// The comment at the very top of the file, which says what a library is for.
    pub fn file_comment(&self) -> String {
        let mut out = Vec::new();
        for line in &self.lines {
            match line.trim().strip_prefix('#') {
                Some(comment) => out.push(comment.strip_prefix(' ').unwrap_or(comment).to_string()),
                None => break,
            }
        }
        out.join("\n")
    }

    /// The source line `line` (from 1), without the indentation.
    pub fn line(&self, line: usize) -> &str {
        self.lines.get(line.wrapping_sub(1)).map_or("", |l| l.trim())
    }

    /// Every name visible from `line`: definitions at the top, and those in
    /// blocks around the line that come before it.
    pub fn visible_at(&self, line: usize) -> Vec<&Def> {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        // Closest first, so a name defined nearby wins over one further up.
        let mut defs: Vec<&Def> = self.defs.iter().collect();
        defs.sort_by_key(|d| std::cmp::Reverse(d.span.line));
        for def in defs {
            let in_reach = def.top || (def.span.line <= line && line <= def.visible_until);
            if in_reach && !matches!(def.kind, DefKind::Test) && seen.insert(def.name.clone()) {
                out.push(def);
            }
        }
        out
    }
}

struct Walker {
    index: Index,
    /// Names in reach: the top of the file first, then each block inside.
    scopes: Vec<HashMap<String, usize>>,
    /// The last line of each of those blocks.
    ends: Vec<usize>,
    /// Libraries from `use` lines.
    modules: Vec<String>,
    /// The function being walked, for its parameters' descriptions.
    function: Option<String>,
}

impl Walker {
    fn define(&mut self, name: &Name, kind: DefKind, end_line: usize) -> usize {
        let top = self.scopes.len() == 1 && self.function.is_none();
        let visible_until = *self.ends.last().unwrap();
        let def = Def { name: name.text.clone(), span: name_span(name), kind, end_line, top, visible_until };
        self.index.defs.push(def);
        let at = self.index.defs.len() - 1;
        self.scopes.last_mut().unwrap().insert(name.text.clone(), at);
        self.mention(name_span(name), Target::Def(at));
        at
    }

    /// Start a block whose names can be used up to line `end`.
    fn open(&mut self, end: usize) {
        self.scopes.push(HashMap::new());
        self.ends.push(end);
    }

    fn close(&mut self) {
        self.scopes.pop();
        self.ends.pop();
    }

    fn mention(&mut self, span: Span, target: Target) {
        self.index.mentions.push(Mention { span, target });
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.scopes.iter().rev().find_map(|s| s.get(name).copied())
    }

    /// Functions, types and `c fn` lines can be used above where they're
    /// written, so they are defined before anything else is walked.
    fn hoist(&mut self, statements: &[Stmt]) {
        for stmt in statements {
            match &stmt.kind {
                // What a `pretend` line does. Its name is the real function's.
                StmtKind::Function(f) if f.name.text.contains(' ') => {}
                StmtKind::Function(f) => {
                    let kind = DefKind::Function {
                        params: f.params.iter().map(|p| p.said()).collect(),
                        settings: f.settings.clone(),
                        server: f.server,
                    };
                    let end = last_line(&f.body, stmt.span.line);
                    self.define(&f.name, kind, end);
                }
                StmtKind::Type(decl) => {
                    let lines = decl.fields.iter().map(|f| f.name.span.line);
                    let lines = lines.chain(decl.operators.iter().map(|o| o.span.line));
                    let end = lines.max().unwrap_or(stmt.span.line);
                    self.define(&decl.name, DefKind::Type { dict: decl.dict, fields: decl.fields.clone() }, end);
                }
                StmtKind::CFunction(c) => {
                    let name = c.rove_name.as_ref().unwrap_or(&c.name);
                    let kind = DefKind::CFunction {
                        params: c.params.iter().map(|(n, t)| (n.text.clone(), t.text.clone())).collect(),
                        returns: c.returns.as_ref().map(|r| r.text.clone()),
                    };
                    self.define(name, kind, stmt.span.line);
                }
                StmtKind::Section { name, body } => {
                    let end = last_line(body, stmt.span.line);
                    self.define(name, DefKind::Section, end);
                }
                _ => {}
            }
        }
    }

    fn block(&mut self, statements: &[Stmt], new_scope: bool) {
        if new_scope {
            let end = (*self.ends.last().unwrap()).min(last_line(statements, 0));
            self.open(end);
            self.hoist(statements);
        }
        for stmt in statements {
            self.stmt(stmt);
        }
        if new_scope {
            self.close();
        }
    }

    fn stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Let { name, value, can_change, kind, .. } => {
                self.kind_said(name, kind);
                self.expr(value);
                self.define(name, DefKind::Value { can_change: *can_change }, stmt.span.line);
            }
            StmtKind::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            StmtKind::If { condition, body, else_body } => {
                self.expr(condition);
                self.block(body, true);
                if let Some(else_body) = else_body {
                    self.block(else_body, true);
                }
            }
            StmtKind::For { name, items, body } => {
                // Each thing in a `list of Message` is a Message.
                if let ExprKind::Name(list) = &items.kind {
                    let list = self.find(list).and_then(|at| self.index.says.get(&self.index.defs[at].span));
                    if let Some(kind) = list.and_then(|kind| list_of(kind)).map(String::from) {
                        self.index.says.insert(name_span(name), kind);
                    }
                }
                self.expr(items);
                self.open(last_line(body, stmt.span.line));
                self.define(name, DefKind::LoopValue, stmt.span.line);
                self.block(body, true);
                self.close();
            }
            StmtKind::While { condition, body } => {
                self.expr(condition);
                self.block(body, true);
            }
            StmtKind::Function(f) => self.function(f),
            StmtKind::Return { value } => {
                if let Some(value) = value {
                    self.expr(value);
                }
            }
            StmtKind::Using { feature, settings, body, section } => {
                let owner = if feature.text == "text" {
                    Some(Owner::Format)
                } else if feature.text.contains('.') {
                    self.owner_dotted(feature)
                } else {
                    self.owner_named(feature)
                };
                self.settings(settings, owner);
                if let Some(section) = section {
                    if let Some(at) = self.find(&section.text) {
                        self.mention(name_span(section), Target::Def(at));
                    }
                }
                if let Some(body) = body {
                    self.block(body, true);
                }
            }
            StmtKind::Section { body, .. } => self.block(body, true),
            StmtKind::Test { name, body, .. } => {
                let shown = Name { text: name.clone(), span: Span::new(stmt.span.line, stmt.span.col, 4) };
                let def = Def {
                    name: name.clone(),
                    span: shown.span,
                    kind: DefKind::Test,
                    end_line: last_line(body, stmt.span.line),
                    top: false,
                    visible_until: 0,
                };
                self.index.defs.push(def);
                self.block(body, true);
            }
            StmtKind::TryPromises { .. } => {}
            StmtKind::Pretend { target, .. } => {
                if target.text.contains('.') {
                    self.owner_dotted(target);
                } else {
                    self.owner_named(target);
                }
            }
            StmtKind::Expect { condition } | StmtKind::Promise { condition, .. } => {
                self.expr(condition);
            }
            StmtKind::UseC { settings, .. } => {
                for setting in settings {
                    self.expr(&setting.value);
                }
            }
            StmtKind::Match { subject, arms } => {
                self.expr(subject);
                for arm in arms {
                    self.open(last_line(&arm.body, arm.pattern.span.line));
                    self.pattern(&arm.pattern);
                    if let Some(guard) = &arm.guard {
                        self.expr(guard);
                    }
                    self.block(&arm.body, true);
                    self.close();
                }
            }
            StmtKind::Expr(expr) => {
                self.expr(expr);
            }
            StmtKind::Type(decl) => {
                for field in &decl.fields {
                    self.kind_said(&field.name, &field.kind);
                    if let Some(default) = &field.default {
                        self.expr(default);
                    }
                }
                for name in decl.operators.iter().map(|o| &o.function) {
                    if let Some(at) = self.find(&name.text) {
                        self.mention(name_span(name), Target::Def(at));
                    }
                }
            }
            StmtKind::CFunction(_) | StmtKind::Use { .. } | StmtKind::Break | StmtKind::Continue => {}
        }
    }

    fn function(&mut self, f: &Function) {
        let outer = self.function.replace(f.name.text.clone());
        self.open(last_line(&f.body, f.name.span.line));
        self.params(&f.params, &f.name.text);
        self.block(&f.body, true);
        self.close();
        self.function = outer;
    }

    /// `m: Message`, `m: chats.Message` or `all: list of Message`.
    fn kind_said(&mut self, name: &Name, kind: &Option<Name>) {
        let Some(kind) = kind else { return };
        self.index.says.insert(name_span(name), kind.text.clone());
        let of = list_of(&kind.text).unwrap_or(&kind.text);
        let len = of.chars().count();
        let of = Name { text: of.to_string(), span: Span::new(kind.span.line, kind.span.col + kind.span.len.saturating_sub(len), len) };
        if of.text.contains('.') {
            self.owner_dotted(&of);
        } else if let Some(at) = self.find(&of.text) {
            self.mention(name_span(&of), Target::Def(at));
        }
    }

    fn params(&mut self, params: &[Param], function: &str) {
        for param in params {
            self.kind_said(&param.name, &param.kind);
            if let Some(default) = &param.default {
                self.expr(default);
            }
            self.define(&param.name, DefKind::Param { function: function.to_string() }, param.name.span.line);
        }
    }

    fn pattern(&mut self, pattern: &Pattern) {
        match &pattern.kind {
            PatternKind::Anything => {}
            PatternKind::Bind(name) => {
                self.define(name, DefKind::MatchValue, name.span.line);
            }
            PatternKind::Value(expr) => {
                self.expr(expr);
            }
            PatternKind::Range(start, end) => {
                self.expr(start);
                self.expr(end);
            }
            PatternKind::List { items, rest } => {
                for item in items {
                    self.pattern(item);
                }
                if let Some(Some(name)) = rest {
                    self.define(name, DefKind::MatchValue, name.span.line);
                }
            }
            PatternKind::Record { module, type_name, fields } => {
                match module {
                    Some(module) => {
                        self.mention(name_span(module), Target::Module(module.text.clone()));
                        let target =
                            Target::Member { module: module.text.clone(), name: type_name.text.clone() };
                        self.mention(name_span(type_name), target);
                    }
                    None => {
                        if let Some(at) = self.find(&type_name.text) {
                            self.mention(name_span(type_name), Target::Def(at));
                        }
                    }
                }
                for (_, pattern) in fields {
                    self.pattern(pattern);
                }
            }
            PatternKind::Either(options) => {
                for option in options {
                    self.pattern(option);
                }
            }
        }
    }

    /// What a plain name refers to, when it's used as a function.
    fn owner_named(&mut self, name: &Name) -> Option<Owner> {
        if let Some(at) = self.find(&name.text) {
            self.mention(name_span(name), Target::Def(at));
            return Some(Owner::Def(at));
        }
        let builtin = rove_library::builtin(&name.text)?;
        self.mention(name_span(name), Target::Builtin(builtin));
        Some(Owner::Builtin(builtin))
    }

    /// What `using time.date <...>` or `using shapes.label <...>` names:
    /// a function in a library from a `use` line, found the way a call is.
    fn owner_dotted(&mut self, name: &Name) -> Option<Owner> {
        let (module, member) = name.text.split_once('.')?;
        if !self.is_module(module) {
            return None;
        }
        let module_span = Span::new(name.span.line, name.span.col, module.chars().count());
        self.mention(module_span, Target::Module(module.to_string()));
        let member_col = name.span.col + name.span.len - member.chars().count();
        let member_span = Span::new(name.span.line, member_col, member.chars().count());
        self.mention(member_span, Target::Member { module: module.to_string(), name: member.to_string() });
        let builtin = rove_library::builtin_module(module).and_then(|m| m.function(member));
        Some(match builtin {
            Some(b) => Owner::Builtin(b),
            None => Owner::Member { module: module.to_string(), name: member.to_string() },
        })
    }

    fn is_module(&self, name: &str) -> bool {
        self.find(name).is_none() && self.modules.iter().any(|m| m == name)
    }

    /// Walk an expression. Gives back whose settings a tag after it would
    /// set, when it is a call to something known.
    fn expr(&mut self, expr: &Expr) -> Option<Owner> {
        match &expr.kind {
            ExprKind::Name(name) => {
                let span = Span::new(expr.span.line, expr.span.col, name.chars().count());
                if let Some(at) = self.find(name) {
                    self.mention(span, Target::Def(at));
                } else if self.modules.iter().any(|m| m == name) {
                    self.mention(span, Target::Module(name.clone()));
                } else if let Some(builtin) = rove_library::builtin(name) {
                    self.mention(span, Target::Builtin(builtin));
                }
            }
            ExprKind::Call { func, args } => {
                let owner = match &func.kind {
                    ExprKind::Name(name) => {
                        let name = Name { text: name.clone(), span: func.span };
                        self.owner_named(&name)
                    }
                    ExprKind::Field { target, name } => match &target.kind {
                        ExprKind::Name(module) if self.is_module(module) => {
                            self.expr(func);
                            let builtin =
                                rove_library::builtin_module(module).and_then(|m| m.function(&name.text));
                            Some(match builtin {
                                Some(b) => Owner::Builtin(b),
                                None => Owner::Member { module: module.clone(), name: name.text.clone() },
                            })
                        }
                        _ => {
                            self.expr(func);
                            None
                        }
                    },
                    _ => {
                        self.expr(func);
                        None
                    }
                };
                for arg in args {
                    self.expr(arg);
                }
                return owner;
            }
            ExprKind::Field { target, name } => match &target.kind {
                ExprKind::Name(module) if self.is_module(module) => {
                    let span = Span::new(target.span.line, target.span.col, module.chars().count());
                    self.mention(span, Target::Module(module.clone()));
                    let member = Target::Member { module: module.clone(), name: name.text.clone() };
                    self.mention(name_span(name), member);
                }
                _ => {
                    self.expr(target);
                    self.mention(name_span(name), Target::Method(name.text.clone()));
                }
            },
            ExprKind::Tagged { expr: inner, settings } => {
                let owner = self.expr(inner);
                self.settings(settings, owner.clone());
                return owner;
            }
            ExprKind::TextWithSlots(parts) => {
                for part in parts {
                    if let TextPart::Slot { expr, format } = part {
                        let owner = self.expr(expr);
                        // In text, digits/width/align shape how the value looks;
                        // anything else belongs to the call inside.
                        for setting in format {
                            let is_format =
                                rove_library::FORMAT_SETTINGS.iter().any(|s| s.name == setting.name.text);
                            let owner = if is_format { Some(Owner::Format) } else { owner.clone() };
                            self.settings(std::slice::from_ref(setting), owner);
                        }
                    }
                }
            }
            ExprKind::List(items) => {
                for item in items {
                    self.expr(item);
                }
            }
            ExprKind::Dict(pairs) => {
                for (key, value) in pairs {
                    self.expr(key);
                    self.expr(value);
                }
            }
            ExprKind::Unary { operand, .. } => {
                self.expr(operand);
            }
            ExprKind::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::IfValue { condition, yes, no } => {
                self.expr(condition);
                self.expr(yes);
                self.expr(no);
            }
            ExprKind::Range { start, end } => {
                self.expr(start);
                self.expr(end);
            }
            ExprKind::Index { target, index } => {
                self.expr(target);
                self.expr(index);
            }
            ExprKind::Named { value, .. } => {
                self.expr(value);
            }
            ExprKind::Try(inner) => {
                self.expr(inner);
            }
            ExprKind::Lambda { params, body } => {
                self.open(expr.span.line);
                self.params(params, "fn");
                self.expr(body);
                self.close();
            }
            ExprKind::Whole(_)
            | ExprKind::Decimal(_)
            | ExprKind::Text(_)
            | ExprKind::Bool(_)
            | ExprKind::Nothing
            | ExprKind::Word(_) => {}
        }
        None
    }

    fn settings(&mut self, settings: &[Setting], owner: Option<Owner>) {
        for setting in settings {
            if let Some(owner) = &owner {
                let target = Target::Setting { owner: owner.clone(), name: setting.name.text.clone() };
                self.mention(name_span(&setting.name), target.clone());
                if let ExprKind::Word(word) = &setting.value.kind {
                    let span =
                        Span::new(setting.value.span.line, setting.value.span.col, word.chars().count());
                    self.mention(span, target);
                    continue;
                }
            }
            self.expr(&setting.value);
        }
    }
}

/// A name's span, as long as the name.
fn name_span(name: &Name) -> Span {
    Span::new(name.span.line, name.span.col, name.text.chars().count())
}

/// The last line of a block of code (or `fallback` for an empty one).
fn last_line(body: &[Stmt], fallback: usize) -> usize {
    body.last().map_or(fallback, |stmt| {
        let inner: Vec<&Vec<Stmt>> = match &stmt.kind {
            StmtKind::If { body, else_body, .. } => {
                else_body.as_ref().map_or_else(|| vec![body], |e| vec![e])
            }
            StmtKind::For { body, .. }
            | StmtKind::While { body, .. }
            | StmtKind::Section { body, .. }
            | StmtKind::Test { body, .. } => vec![body],
            StmtKind::Function(f) => vec![&f.body],
            StmtKind::Using { body: Some(body), .. } => vec![body],
            StmtKind::Match { arms, .. } => arms.last().map(|a| vec![&a.body]).unwrap_or_default(),
            _ => Vec::new(),
        };
        inner
            .into_iter()
            .map(|b| last_line(b, stmt.span.line))
            .max()
            .unwrap_or(stmt.span.line)
            .max(stmt.span.line)
    })
}

/// Read the libraries a file uses, so their definitions can be shown.
pub fn libraries(uses: &[String], file: &Path) -> HashMap<String, Library> {
    let mut out = HashMap::new();
    for name in uses {
        if out.contains_key(name) {
            continue;
        }
        if let Some(builtin) = rove_library::builtin_module(name) {
            let library = Library { builtin: Some(builtin), path: None, index: None };
            out.insert(name.clone(), library);
            continue;
        }
        let (path, text) = match rove_library::standard_library(name) {
            Some(text) => (standard_copy(name, text), text.to_string()),
            None => match crate::load::find(name, file) {
                Some(path) => match std::fs::read_to_string(&path) {
                    Ok(text) => (Some(path), text),
                    Err(_) => continue,
                },
                None => continue,
            },
        };
        let index = rove_reader::read(&text).ok().map(|program| Index::build(&program, &text));
        out.insert(name.clone(), Library { builtin: None, path, index });
    }
    out
}

/// A copy of a standard library on disk, so "go to definition" can open it.
fn standard_copy(name: &str, text: &str) -> Option<PathBuf> {
    let folder = std::env::temp_dir().join("rove-editor").join("standard-library");
    std::fs::create_dir_all(&folder).ok()?;
    let path = folder.join(format!("{name}.rv"));
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
        std::fs::write(&path, text).ok()?;
    }
    Some(path)
}

/// A setting a function declares, shown like the built-ins' settings.
pub fn declared_setting_shown(decl: &SettingDecl) -> (String, String) {
    match &decl.kind {
        DeclaredKind::Choice { choices, default } => {
            let words: Vec<&str> = choices.iter().map(|c| c.text.as_str()).collect();
            (words.join(" | "), default.text.clone())
        }
        DeclaredKind::Number { default } => ("a number".into(), number_shown(default)),
        DeclaredKind::Text { default } => ("some text".into(), format!("\"{default}\"")),
    }
}

fn number_shown(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Whole(n) => n.to_string(),
        ExprKind::Decimal(n) => n.to_string(),
        ExprKind::Unary { operand, .. } => format!("-{}", number_shown(operand)),
        _ => "?".into(),
    }
}
