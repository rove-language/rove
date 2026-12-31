//! The syntax tree: what the parser hands to the rest of Rove.
//!
//! Every statement and expression carries a [`Span`] so later stages can
//! point at the exact spot when something goes wrong. For operators that is
//! the operator itself (so "can't add text and a number" underlines the
//! `+`), for calls it's the start of the function name, and for tags it's
//! the opening bracket.

use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub statements: Vec<Stmt>,
}

impl Program {
    /// Is there a function for `rove test` to try? True only once
    /// `promises.rs` has added its lines, which come last.
    pub fn has_promises(&self) -> bool {
        matches!(self.statements.last(), Some(Stmt { kind: StmtKind::TryPromises { .. }, .. }))
    }
}

/// A name as written in the source, with where it was written.
#[derive(Debug, Clone, PartialEq)]
pub struct Name {
    pub text: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    /// `let x = 1` makes a value that stays the same; `var x = 1` one that can change.
    Let {
        name: Name,
        value: Expr,
        can_change: bool,
        /// `let price: number = 5`: the kind of value it holds, and whether it
        /// says `or nothing`.
        kind: Option<Name>,
        maybe: bool,
    },
    /// `x = 1`, `x += 1`, `items[0] = 1`
    Assign {
        target: Expr,
        op: AssignOp,
        value: Expr,
    },
    /// `else if` is stored as an `If` alone in the `else_body`.
    If {
        condition: Expr,
        body: Vec<Stmt>,
        else_body: Option<Vec<Stmt>>,
    },
    For {
        name: Name,
        items: Expr,
        body: Vec<Stmt>,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
    },
    Function(Function),
    Return {
        value: Option<Expr>,
    },
    Break,
    Continue,
    /// `using sort <method: quick>` applies to the rest of the file, or only
    /// to `body` when the line ends with `:` and an indented block.
    Using {
        feature: Name,
        settings: Vec<Setting>,
        body: Option<Vec<Stmt>>,
        /// `using sort <method: radix> in <reports>`: only inside that section.
        section: Option<Name>,
    },
    /// `use robot` brings in a library. Its functions and values are then
    /// reached through its name: `robot_sim.follow(path)`.
    /// `<keep_passing>:` and the code under it: a named part of the
    /// program. See `lower.rs` for what it means.
    Section {
        name: Name,
        body: Vec<Stmt>,
    },
    /// `test "adding works":` and the code under it. Runs only under
    /// `rove test`.
    /// `test "order doesn't matter" for any a, b:` has values nobody chose;
    /// `promises.rs` makes a function of one like that.
    Test {
        name: String,
        params: Vec<Param>,
        body: Vec<Stmt>,
    },
    /// `expect add(2, 3) == 5`, inside a test.
    Expect {
        condition: Expr,
    },
    /// `pretend files.read(path):` and the code under it, inside a test: until
    /// the test ends, every call to `files.read` runs that code instead. The
    /// code is kept as a function next to this, called `stand_in`.
    Pretend {
        /// `files.read`, or a function of the program's own.
        target: Name,
        /// `pretend files.read`: no ordinary name has a space.
        stand_in: Name,
        /// How many values the code takes.
        takes: usize,
    },
    /// `needs marks.length > 0` or `promises result >= 0`, at the top of a
    /// function: what has to be true when it's called, and what is true of
    /// the value it gives back. See `promises.rs` for what they mean.
    Promise {
        /// `needs`, not `promises`.
        needs: bool,
        /// The function it's about, for reports; filled in by `promises.rs`.
        function: String,
        condition: Expr,
    },
    /// Added by `promises.rs` at the end of the file, for each function at
    /// the top of it that needs or promises something: under `rove test`,
    /// call it with made-up values and see whether its promises hold.
    TryPromises {
        function: Name,
        params: Vec<String>,
        /// It promises something, and doesn't only say what it needs.
        promises: bool,
    },
    /// `use c "pigpio.h" <link: pigpio>`: a C header to include and
    /// libraries to link, so `c fn` lines can call into C.
    UseC {
        header: Option<String>,
        settings: Vec<Setting>,
        /// `use cpp "robot.hpp"`: the header is C++, so Rove reaches it
        /// through small C++ bridge functions it writes itself.
        cpp: bool,
    },
    /// `c fn gpioWrite(pin: int, level: int) -> int`: a C function Rove can call.
    CFunction(CFunction),
    /// `type Player:` and its fields.
    Type(TypeDecl),
    /// `match value:` and its cases, tried from the top.
    Match {
        subject: Expr,
        arms: Vec<MatchArm>,
    },
    Use {
        module: Name,
    },
    /// An expression used as a statement, usually a call like `print(x)`.
    Expr(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: Name,
    pub params: Vec<Param>,
    /// The settings this function offers, like `<style: friendly | formal = friendly>`.
    pub settings: Vec<SettingDecl>,
    pub body: Vec<Stmt>,
    /// Written as `fn double(x) = x * 2`. The body is then a single `return`.
    pub one_line: bool,
    /// Written as `server fn save(note)`: a page never gets its code.
    pub server: bool,
}

impl Function {
    /// Can a call to it be refused? It has a `needs` line, or says what kind
    /// of value goes in one of its parameters.
    pub fn has_needs(&self) -> bool {
        self.needs_line() || self.params.iter().any(Param::checks)
    }

    /// Is it a test that takes values nobody chose? See `promises.rs`.
    pub fn is_rule(&self) -> bool {
        self.name.text.starts_with('"')
    }

    pub fn needs_line(&self) -> bool {
        self.body.iter().any(|s| matches!(s.kind, StmtKind::Promise { needs: true, .. }))
    }
}

/// A function parameter, like `height = width` in `fn area(width, height = width)`,
/// or `width: number`, which says what kind of value it takes. `kind` can
/// also list the words it takes, like `plain | primary`: see `kind_words`.
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: Name,
    pub kind: Option<Name>,
    /// `person: dict or nothing`.
    pub maybe: bool,
    pub default: Option<Expr>,
}

impl Param {
    /// Does it say it takes only one kind of value?
    pub fn checks(&self) -> bool {
        self.kind.as_ref().is_some_and(|k| k.text != "any")
    }

    /// `to: text = nothing` can be left out, so it takes `nothing` too.
    pub fn or_nothing(&self) -> bool {
        self.maybe || starts_as_nothing(&self.default)
    }

    /// `name: kind`, as written.
    pub fn said(&self) -> String {
        said(&self.name, &self.kind, self.maybe)
    }
}

pub fn said(name: &Name, kind: &Option<Name>, maybe: bool) -> String {
    let text = &name.text;
    let plain = text.chars().all(|c| c.is_alphanumeric() || c == '_') && !text.starts_with(|c: char| c.is_ascii_digit());
    let name = if plain { text.clone() } else { format!("\"{text}\"") };
    match kind {
        Some(kind) => format!("{name}: {}{}", kind.text, if maybe { " or nothing" } else { "" }),
        None => name,
    }
}

/// The kinds of value a field or a parameter can hold, besides a type's name.
pub const VALUE_KINDS: [&str; 7] = ["number", "text", "bool", "list", "dict", "function", "any"];

/// The words of a kind like `plain | primary`, which takes only those. A
/// word that isn't a plain name is written in quotes: `"text" | image`.
pub fn kind_words(kind: &str) -> Option<Vec<&str>> {
    let lists = kind.starts_with('"') || kind.contains(" | ");
    lists.then(|| kind.split(" | ").map(|word| word.trim_matches('"')).collect())
}

/// The kind of what's in the list, for a kind like `list of Message`.
pub fn list_of(kind: &str) -> Option<&str> {
    kind.strip_prefix("list of ")
}

fn starts_as_nothing(default: &Option<Expr>) -> bool {
    matches!(default, Some(Expr { kind: ExprKind::Nothing, .. }))
}

/// A setting declared by a function, like `<style: friendly | formal>`,
/// `<port: number = 8000>` or `<host: text = "localhost">`.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingDecl {
    pub name: Name,
    pub kind: DeclaredKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DeclaredKind {
    /// Choice words. Without an explicit `= ...`, the first is the default.
    Choice { choices: Vec<Name>, default: Name },
    /// Any number, with its default written out.
    Number { default: Expr },
    /// Any text, with its default.
    Text { default: String },
}

/// One `name: value` pair inside a settings tag.
#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    pub name: Name,
    pub value: Expr,
}

/// A C function, with the C type of each value and of what it gives back.
#[derive(Debug, Clone, PartialEq)]
pub struct CFunction {
    /// The C name. For a `cpp fn` line, a C++ name: `geo::area` for a
    /// function in a namespace, `Motor.spin` for a method of a class, and
    /// `Motor.new` and `Motor.delete` for making and freeing an object.
    pub name: Name,
    /// `c fn round(x: double) -> double as c_round`: the name Rove code
    /// calls it by, when that's not the C name.
    pub rove_name: Option<Name>,
    pub params: Vec<(Name, Name)>,
    /// None for `void`, when nothing comes back.
    pub returns: Option<Name>,
    /// A `cpp fn` line, for a C++ function.
    pub cpp: bool,
    /// `-> pointer <free: tally_free>`: the `c fn` that takes the pointer
    /// back. Rove calls it once nothing in the program uses the pointer.
    pub free: Option<Name>,
}

impl CFunction {
    /// The name Rove code calls it by. `as` gives one; otherwise it's the C
    /// name, and for C++ the last part of it: `geo::area` is `area`, and a
    /// method like `Motor.spin` is `motor_spin`, so methods of different
    /// classes don't clash.
    pub fn rove_name(&self) -> Name {
        if let Some(name) = &self.rove_name {
            return name.clone();
        }
        if !self.cpp {
            return self.name.clone();
        }
        let last = self.name.text.rsplit("::").next().unwrap_or(&self.name.text);
        let text = match last.split_once('.') {
            Some((class, method)) => format!("{}_{method}", class.to_lowercase()),
            None => last.to_string(),
        };
        Name { text, span: self.name.span }
    }

    /// For a method, `Motor.spin`: the class and the method's name.
    pub fn cpp_method(&self) -> Option<(&str, &str)> {
        if self.cpp {
            self.name.text.rsplit_once('.')
        } else {
            None
        }
    }
}

/// The C types a `c fn` line can use.
pub const C_TYPES: [&str; 11] =
    ["int", "long", "int64", "uint", "uint8", "double", "float", "bool", "text", "pointer", "void"];

/// A shape of data: `type Player:` with a field on each line under it.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeDecl {
    pub name: Name,
    /// `dict Message:`: it says what the dictionaries called that hold, and
    /// `fields` are their keys.
    pub dict: bool,
    pub fields: Vec<FieldDecl>,
    pub operators: Vec<OperatorDecl>,
}

impl TypeDecl {
    /// "011" when the second and third field have a default, or nothing
    /// when none has.
    pub fn defaults(&self) -> Option<String> {
        let has = |f: &FieldDecl| if f.default.is_some() { '1' } else { '0' };
        self.fields.iter().any(|f| f.default.is_some()).then(|| self.fields.iter().map(has).collect())
    }
}

/// `+ = plus` in a type: `a + b` calls `plus(a, b)` when a or b is one.
#[derive(Debug, Clone, PartialEq)]
pub struct OperatorDecl {
    pub op: BinaryOp,
    pub span: Span,
    pub function: Name,
}

/// `score: number = 0`. Both the kind and the default are optional.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldDecl {
    pub name: Name,
    pub kind: Option<Name>,
    /// `paid: text or nothing`.
    pub maybe: bool,
    pub default: Option<Expr>,
}

impl FieldDecl {
    /// `paid: text = nothing` starts as `nothing`, so it can hold that too.
    pub fn or_nothing(&self) -> bool {
        self.maybe || starts_as_nothing(&self.default)
    }

    /// `name: kind`, as written.
    pub fn said(&self) -> String {
        said(&self.name, &self.kind, self.maybe)
    }
}

/// One case of a `match`: `"rain" | "snow" => print("Take a coat")`, or
/// `n if n > 10 =>` followed by an indented block.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    pub kind: PatternKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PatternKind {
    /// `_` fits anything.
    Anything,
    /// A name fits anything, and holds the value inside the case.
    Bind(Name),
    /// A value written out: a number, text, true, false or nothing.
    Value(Expr),
    /// `1...5` fits a number from 1 to 5.
    Range(Expr, Expr),
    /// `[first, second]` fits a list of exactly that many items. With
    /// `...rest` (or just `...`) at the end, it fits longer lists too.
    List { items: Vec<Pattern>, rest: Option<Option<Name>> },
    /// `Player(name: n, score: 0)` fits a Player whose fields fit. Fields
    /// not listed can be anything. `module` is set for `geo.Point(...)`.
    Record { module: Option<Name>, type_name: Name, fields: Vec<(Name, Pattern)> },
    /// `"rain" | "snow"` fits if any of them fits.
    Either(Vec<Pattern>),
}

impl Pattern {
    /// The names this pattern holds values in, in order.
    pub fn names(&self) -> Vec<&Name> {
        match &self.kind {
            PatternKind::Bind(name) => vec![name],
            PatternKind::List { items, rest } => {
                let mut out: Vec<&Name> = items.iter().flat_map(Pattern::names).collect();
                if let Some(Some(name)) = rest {
                    out.push(name);
                }
                out
            }
            PatternKind::Either(options) => options.iter().flat_map(Pattern::names).collect(),
            PatternKind::Record { fields, .. } => fields.iter().flat_map(|(_, p)| p.names()).collect(),
            _ => Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Whole(i64),
    Decimal(f64),
    /// Text with no `{slots}`, escapes already turned into real characters.
    Text(String),
    /// Text with at least one `{slot}`, like `"Hi {name}!"`.
    TextWithSlots(Vec<TextPart>),
    Bool(bool),
    Nothing,
    Name(String),
    /// A bare word in a settings tag, like `high_first` in `<order: high_first>`.
    /// It's a choice, not a variable, so it gets its own kind.
    Word(String),
    List(Vec<Expr>),
    /// A dictionary: `{"Mia": 91, "Zed": 78}`, each key with its value.
    Dict(Vec<(Expr, Expr)>),
    Unary {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `1...5`: both ends included.
    Range {
        start: Box<Expr>,
        end: Box<Expr>,
    },
    /// `if ready: "yes" else: "no"`, where a value goes.
    IfValue {
        condition: Box<Expr>,
        yes: Box<Expr>,
        no: Box<Expr>,
    },
    /// A pipeline `a |> f(b)` is read as the plain call `f(a, b)`.
    Call {
        func: Box<Expr>,
        args: Vec<Expr>,
    },
    Index {
        target: Box<Expr>,
        index: Box<Expr>,
    },
    Field {
        target: Box<Expr>,
        name: Name,
    },
    /// A value or call with a settings tag after it: `sort(x) <order: high_first>`.
    Tagged {
        expr: Box<Expr>,
        settings: Vec<Setting>,
    },
    /// `name: "Zed"` inside the brackets of a call, like `Player(name: "Zed")`.
    Named {
        name: Name,
        value: Box<Expr>,
    },
    /// `value?`: the value inside an `ok(...)`, or, for an `err(...)` or
    /// nothing, give that back from the function at once.
    Try(Box<Expr>),
    /// A function with no name: `fn(s) = s > 50`.
    Lambda {
        params: Vec<Param>,
        body: Box<Expr>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum TextPart {
    Plain(String),
    /// A `{slot}` in text. `format` holds the settings that change how the
    /// value is shown, like `digits` in `{avg <digits: 1>}`.
    Slot {
        expr: Expr,
        format: Vec<Setting>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Negative,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Equal,
    NotEqual,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    And,
    Or,
    /// `a or else b`: what `a` came to, or `b` if it failed or is nothing.
    OrElse,
}

impl BinaryOp {
    const ALL: [(BinaryOp, &'static str); 14] = [
        (BinaryOp::Add, "+"),
        (BinaryOp::Subtract, "-"),
        (BinaryOp::Multiply, "*"),
        (BinaryOp::Divide, "/"),
        (BinaryOp::Remainder, "%"),
        (BinaryOp::Equal, "=="),
        (BinaryOp::NotEqual, "!="),
        (BinaryOp::Less, "<"),
        (BinaryOp::LessOrEqual, "<="),
        (BinaryOp::Greater, ">"),
        (BinaryOp::GreaterOrEqual, ">="),
        (BinaryOp::And, "and"),
        (BinaryOp::Or, "or"),
        (BinaryOp::OrElse, "or else"),
    ];

    pub fn from_symbol(symbol: &str) -> Option<BinaryOp> {
        Self::ALL.iter().find(|(_, s)| *s == symbol).map(|(op, _)| *op)
    }

    pub fn symbol(self) -> &'static str {
        Self::ALL.iter().find(|(op, _)| *op == self).map(|(_, s)| *s).unwrap()
    }

    pub fn is_comparison(self) -> bool {
        use BinaryOp::*;
        matches!(self, Equal | NotEqual | Less | LessOrEqual | Greater | GreaterOrEqual)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Set,
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl AssignOp {
    const ALL: [(AssignOp, &'static str); 5] = [
        (AssignOp::Set, "="),
        (AssignOp::Add, "+="),
        (AssignOp::Subtract, "-="),
        (AssignOp::Multiply, "*="),
        (AssignOp::Divide, "/="),
    ];

    pub fn from_symbol(symbol: &str) -> Option<AssignOp> {
        Self::ALL.iter().find(|(_, s)| *s == symbol).map(|(op, _)| *op)
    }

    pub fn symbol(self) -> &'static str {
        Self::ALL.iter().find(|(op, _)| *op == self).map(|(_, s)| *s).unwrap()
    }
}
