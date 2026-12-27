//! Slips of the finger in words that are only text: a dictionary's keys,
//! the words that go with one, like "done" in `{"state": "done"}`, and the
//! tags, attributes, events and classes of a page.
//!
//! No single line shows such a mistake, but the whole project does. A key
//! that's made and never read, one letter away from a key that is read, is
//! most likely that key. So is a state that's compared with and never made.
//! A word with nothing near it is left alone: it may be for another program.
//! So is one that's written more than once: that's meant.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use rove_checker::{expressions, key, without_name, Callee, Checked, Key};
use rove_reader::ast::*;
use rove_reader::error::edit_distance;
use rove_reader::lower::blocks;
use rove_reader::{Program, RoveError, Span};

use crate::load::Loaded;
use crate::project::{checked_module, each_expr, inside, key_read, note, text_of};

const TAGS: &str = "a abbr address area article aside audio b base blockquote body br button canvas caption circle cite code col \
colgroup data datalist dd defs del details dfn dialog div dl dt ellipse em embed fieldset figcaption figure footer form g h1 h2 h3 \
h4 h5 h6 head header hgroup hr html i iframe img input ins kbd label legend li line link main map mark mask menu meta meter nav \
noscript object ol optgroup option output p path pattern picture polygon polyline pre progress q rect rp rt ruby s samp script \
search section select slot small source span stop strong style sub summary sup svg symbol table tbody td template text textarea \
tfoot th thead time title tr track tspan u ul use var video wbr";

const ATTRIBUTES: &str = "accept action align allow alt async autocapitalize autocomplete autofocus autoplay capture charset \
checked class color cols colspan content contenteditable controls coords crossorigin cursor data datetime default defer dir \
disabled download draggable enctype enterkeyhint fill focusable font for form formaction frameborder headers height hidden high \
href hreflang icon id inert inputmode integrity is itemprop kind label lang language list loading loop low max maxlength media \
method min minlength multiple muted name nonce novalidate opacity open optimum pattern placeholder points popover poster \
preload property radius readonly referrerpolicy rel required reversed role rows rowspan sandbox scope selected shape size sizes \
slot span spellcheck src srcdoc srclang srcset start step stroke style summary tabindex target text title transform translate \
type usemap value view viewbox width wrap";

/// What a browser says with each request.
const HEADERS: &str = "accept accept-encoding accept-language authorization cache-control content-length content-type cookie \
date etag forwarded from host if-modified-since if-none-match last-event-id origin referer user-agent x-forwarded-for \
x-forwarded-host x-forwarded-proto";

const EVENTS: &str = "abort animationend animationstart beforeinput beforeunload blur cancel canplay change click close \
contextmenu copy cut dblclick drag dragend dragenter dragleave dragover dragstart drop ended error focus focusin focusout \
hashchange input invalid keydown keypress keyup load loadeddata message mousedown mouseenter mouseleave mousemove mouseout \
mouseover mouseup offline online paste pause play playing pointercancel pointerdown pointerenter pointerleave pointermove \
pointerup popstate progress reset resize scroll scrollend select storage submit timeupdate toggle touchcancel touchend \
touchmove touchstart transitionend unload visibilitychange volumechange waiting wheel";

/// Words one letter apart that are both real, and both likely in a program.
const BOTH_REAL: [(&str, &str); 14] = [
    ("angel", "angle"), ("board", "broad"), ("causal", "casual"), ("dairy", "diary"), ("form", "from"), ("lost", "lots"),
    ("place", "plane"), ("price", "prize"), ("quiet", "quite"), ("signed", "singed"), ("text", "test"), ("tired", "tried"),
    ("title", "tile"), ("trail", "trial"),
];

#[derive(Default)]
struct Seen {
    made: BTreeSet<String>,
    looked_for: BTreeSet<String>,
    /// Written down as one there can be, in a type, a `dict` or a list of
    /// words, and how often.
    listed: BTreeMap<String, usize>,
}

/// What a word is, where it's written in the program itself.
enum Role {
    /// A key; `beside`: the others in the same dictionary.
    Key { beside: Vec<String> },
    /// It goes with this key.
    With(String),
    /// A key that a `dict` lists, or a word listed for this key; `beside`: the
    /// others on the list.
    Listed { of: Option<String>, beside: Vec<String> },
    Tag,
    Attribute,
    Header,
    Event,
    Class,
}

struct Place {
    role: Role,
    word: String,
    span: Span,
    is_made: bool,
}

#[derive(Default)]
pub struct Words {
    keys: Seen,
    /// The words that go with each key.
    with: HashMap<String, Seen>,
    /// Text in SQL that goes with no column that can be told.
    others: HashSet<String>,
    /// Classes in the style sheets.
    classes: BTreeSet<String>,
    /// How often each word is written, in every file together.
    times: HashMap<String, usize>,
    places: Vec<Place>,
}

type Held<'a> = HashMap<&'a str, Vec<&'a Expr>>;

impl Words {
    /// A column can be read and filled in by SQL.
    pub fn column(&mut self, name: &str) {
        self.both(name);
    }

    fn both(&mut self, key: &str) {
        self.keys.made.insert(key.to_string());
        self.keys.looked_for.insert(key.to_string());
    }

    /// `ours`: it's a file of the project, and not a package.
    pub fn look_through(&mut self, program: &Program, checked: Option<&Checked>, ours: bool) {
        each_expr(&program.statements, &mut |e| match &e.kind {
            ExprKind::Text(text) => {
                for word in text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-') {
                    self.wrote(word);
                }
            }
            ExprKind::Field { name, .. } => self.wrote(&name.text),
            _ => {}
        });
        self.look(program, checked, ours, 1);
    }

    fn wrote_often(&self, word: &str) -> bool {
        self.times.get(word).is_some_and(|times| *times > 1)
    }

    fn wrote(&mut self, word: &str) {
        *self.times.entry(word.to_string()).or_default() += 1;
    }

    /// `first`: 1 when these lines weren't looked at before, or 0.
    fn look(&mut self, program: &Program, checked: Option<&Checked>, ours: bool, first: usize) {
        self.places.clear();
        Look { words: self, program, checked, ours, first }.block(&program.statements, &mut HashMap::new());
    }

    /// The classes in the .css files here and in the folders below.
    pub fn style_sheets(&mut self, folder: &Path) {
        let mut folders = vec![(folder.to_path_buf(), 0)];
        while let Some((folder, deep)) = folders.pop() {
            for path in std::fs::read_dir(folder).into_iter().flatten().filter_map(|e| Some(e.ok()?.path())) {
                let hidden = path.file_name().is_none_or(|n| n.to_string_lossy().starts_with('.'));
                if path.is_dir() && deep < 3 && !hidden && !path.ends_with("rove_packages") && !path.ends_with("node_modules") {
                    folders.push((path, deep + 1));
                } else if path.extension().is_some_and(|e| e == "css") {
                    self.styles(&std::fs::read_to_string(path).unwrap_or_default());
                }
            }
        }
    }

    fn styles(&mut self, css: &str) {
        for part in css.split('.').skip(1) {
            let name: String = part.chars().take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_')).collect();
            if name.starts_with(|c: char| c.is_alphabetic()) {
                self.classes.insert(name);
            }
        }
    }

    pub fn slips(&mut self, main: &Loaded, out: &mut Vec<RoveError>) {
        // Once more, for where they are in this file.
        self.look(&main.program, Some(&main.checked), true, 0);
        let none = Seen::default();
        let mut told = HashSet::new();
        let known = |words: &str| words.split(' ').map(str::to_string).collect::<BTreeSet<_>>();
        let web = [TAGS, ATTRIBUTES, EVENTS, HEADERS].map(known);
        for Place { role, word, span, is_made } in &self.places {
            if self.wrote_often(word) {
                continue;
            }
            let (message, near) = match role {
                Role::Key { beside } => {
                    if self.keys.has(word, *is_made) || web.iter().any(|words| words.contains(word)) {
                        continue;
                    }
                    let candidates = self.keys.others(*is_made, self);
                    let near = nearest(word, &candidates, |other| !beside.iter().any(|b| b == other));
                    (if *is_made { format!("nothing reads the key \"{word}\".") } else { format!("nothing makes the key \"{word}\".") }, near)
                }
                Role::With(name) => {
                    let with = self.with.get(name).unwrap_or(&none);
                    if with.has(word, *is_made) || self.others.contains(word) {
                        continue;
                    }
                    let near = nearest(word, &with.others(*is_made, self), |other| !self.others.contains(other));
                    (if *is_made { format!("nothing looks for {name} \"{word}\".") } else { format!("nothing makes {name} \"{word}\".") }, near)
                }
                Role::Listed { of, beside } => {
                    let seen = of.as_ref().map_or(Some(&self.keys), |of| self.with.get(of)).unwrap_or(&none);
                    if seen.made.contains(word) || seen.looked_for.contains(word) || seen.listed.get(word) > Some(&1) {
                        continue;
                    }
                    let candidates = &seen.others(true, self) | &seen.others(false, self);
                    let near = nearest(word, &candidates, |other| !beside.iter().any(|b| b == other));
                    (format!("nothing else here has {} \"{word}\".", of.as_deref().unwrap_or("the key")), near)
                }
                Role::Tag => (format!("a page has no tag called \"{word}\"."), near_known(word, &web[0])),
                Role::Attribute => (format!("a page has no attribute called \"{word}\"."), near_known(word, &web[1])),
                Role::Event => (format!("a page has no event called \"{word}\"."), near_known(word, &web[2])),
                Role::Header => (format!("a browser sends no header called \"{word}\"."), near_known(word, &web[3])),
                Role::Class => (format!("no style sheet has the class \"{word}\"."), near_known(word, &self.classes)),
            };
            let Some(near) = near else { continue };
            if told.insert(key(*span)) {
                out.push(note(message, *span).with_pointer(format!("did you mean \"{near}\"?")));
            }
        }
    }
}

impl Seen {
    /// Is a word among those it has to be: one that's made, the ones looked
    /// for? One that's listed is both.
    fn has(&self, word: &str, is_made: bool) -> bool {
        let theirs = if is_made { &self.looked_for } else { &self.made };
        theirs.contains(word) || self.listed.contains_key(word)
    }

    /// Those, and the ones written more than once, so they're meant.
    fn others(&self, is_made: bool, words: &Words) -> BTreeSet<String> {
        let (theirs, own) = if is_made { (&self.looked_for, &self.made) } else { (&self.made, &self.looked_for) };
        let often = own.iter().filter(|word| words.wrote_often(word));
        theirs.iter().chain(self.listed.keys()).chain(often).cloned().collect()
    }
}

fn near_known(word: &str, known: &BTreeSet<String>) -> Option<String> {
    if known.contains(word) { None } else { nearest(word, known, |_| true) }
}

/// The word that this one is a slip away from: two letters that changed
/// places, or one that's wrong, missing or there twice. Not one at the end,
/// which more often makes another word, like `item` and `items`.
fn nearest(word: &str, among: &BTreeSet<String>, fits: impl Fn(&str) -> bool) -> Option<String> {
    let slip = |other: &str| {
        let last_is_doubled = word.starts_with(other) && word.chars().rev().nth(1) == word.chars().next_back();
        word.chars().count() >= 3
            && (other.chars().count() >= 4 || other.chars().count() == 3 && last_is_doubled)
            && edit_distance(word, other) == 1
            && word.chars().next() == other.chars().next()
            && (!word.starts_with(other) || last_is_doubled)
            && !other.starts_with(word)
            && word.chars().filter(char::is_ascii_digit).eq(other.chars().filter(char::is_ascii_digit))
            && !BOTH_REAL.contains(&(word, other))
            && !BOTH_REAL.contains(&(other, word))
            && !one_ends_differently(word, other)
    };
    among.iter().find(|other| slip(other) && fits(other)).cloned()
}

/// `date` and `data`, `sent` and `send`: only the last letter isn't the same.
fn one_ends_differently(a: &str, b: &str) -> bool {
    let without_last = |w: &str| w.char_indices().next_back().map_or(0, |(i, _)| i);
    a.len() == b.len() && a[..without_last(a)] == b[..without_last(b)]
}

struct Look<'w, 'a> {
    words: &'w mut Words,
    program: &'a Program,
    checked: Option<&'a Checked>,
    ours: bool,
    first: usize,
}

impl<'a> Look<'_, 'a> {
    /// `held`: the text each name in this function can be.
    fn block(&mut self, statements: &'a [Stmt], held: &mut Held<'a>) {
        for stmt in statements {
            match &stmt.kind {
                StmtKind::Let { name, value, .. } => {
                    held.insert(&name.text, vec![value]);
                }
                StmtKind::Assign { target, value, .. } => match &target.kind {
                    ExprKind::Name(name) => held.entry(name).or_default().push(value),
                    _ => {
                        if let Some(key) = key_read(target) {
                            self.words.keys.made.insert(key.to_string());
                            self.makes(key, value, held);
                        }
                    }
                },
                StmtKind::Match { subject, arms } => {
                    if let Some(key) = key_read(subject) {
                        for arm in arms {
                            self.pattern(key, &arm.pattern);
                        }
                    }
                }
                StmtKind::Type(decl) => {
                    let names: Vec<String> = decl.fields.iter().map(|f| f.name.text.clone()).collect();
                    for Name { text, span } in decl.fields.iter().map(|f| &f.name) {
                        *self.words.keys.listed.entry(text.clone()).or_default() += self.first;
                        if decl.dict {
                            self.place(Role::Listed { of: None, beside: names.clone() }, text, *span, true);
                        }
                    }
                    for field in &decl.fields {
                        self.lists(&field.name.text, &field.kind);
                    }
                }
                StmtKind::Function(function) => {
                    for param in &function.params {
                        self.lists(&param.name.text, &param.kind);
                    }
                }
                _ => {}
            }
            for expr in expressions(stmt) {
                let mut found = Vec::new();
                inside(expr, &mut |e| found.push(e));
                // The "trim" of `name.trim()` isn't a key.
                let called = |e: &Expr| match &e.kind {
                    ExprKind::Call { func, .. } => Some(key(func.span)).filter(|_| matches!(func.kind, ExprKind::Field { .. })),
                    _ => None,
                };
                let methods: HashSet<Key> = found.iter().filter_map(|e| called(e)).collect();
                for expr in found {
                    if !matches!(expr.kind, ExprKind::Field { .. }) || !methods.contains(&key(expr.span)) {
                        self.expr(expr, held);
                    }
                }
            }
            if let StmtKind::Function(function) = &stmt.kind {
                self.block(&function.body, &mut held.clone());
            } else {
                for block in blocks(stmt) {
                    self.block(block, held);
                }
            }
        }
    }

    /// A field or a parameter that lists its words makes and knows them all.
    fn lists(&mut self, name: &str, kind: &Option<Name>) {
        let Some(kind) = kind else { return };
        let words: Vec<String> = kind_words(&kind.text).unwrap_or_default().into_iter().map(String::from).collect();
        let mut at = kind.span.col;
        for (word, written) in words.iter().zip(kind.text.split(" | ")) {
            let seen = self.words.with.entry(name.to_string()).or_default();
            *seen.listed.entry(word.clone()).or_default() += self.first;
            let span = Span::new(kind.span.line, at, written.chars().count());
            at += written.chars().count() + 3;
            // Written closer together or further apart, it's somewhere else.
            if kind.span.len == kind.text.chars().count() {
                self.place(Role::Listed { of: Some(name.to_string()), beside: words.clone() }, word, span, true);
            }
        }
    }

    fn pattern(&mut self, key: &str, pattern: &Pattern) {
        match &pattern.kind {
            PatternKind::Value(value) => self.looks_for(key, value),
            PatternKind::Either(several) => several.iter().for_each(|p| self.pattern(key, p)),
            _ => {}
        }
    }

    fn place(&mut self, role: Role, word: &str, span: Span, is_made: bool) {
        self.words.places.push(Place { role, word: word.to_string(), span, is_made });
    }

    fn reads(&mut self, name: &str, span: Span) {
        self.words.keys.looked_for.insert(name.to_string());
        self.place(Role::Key { beside: Vec::new() }, name, span, false);
    }

    fn expr(&mut self, expr: &'a Expr, held: &Held<'a>) {
        match &expr.kind {
            ExprKind::Dict(pairs) => {
                let names: Vec<&str> = pairs.iter().filter_map(|(k, _)| text_of(k)).collect();
                for (key, value) in pairs {
                    if let Some(name) = text_of(key) {
                        self.words.keys.made.insert(name.to_string());
                        let beside = names.iter().map(|n| n.to_string()).collect();
                        self.place(Role::Key { beside }, name, key.span, true);
                        self.makes(name, value, held);
                    }
                }
            }
            ExprKind::Field { target, name } => {
                // `settings.mode` is the function's own, and not a key.
                if !matches!(&target.kind, ExprKind::Name(n) if n == "settings" || checked_module(n, self.program)) {
                    self.reads(&name.text, name.span);
                }
            }
            ExprKind::Index { index, .. } => {
                if let Some(name) = text_of(index) {
                    self.reads(name, index.span);
                }
            }
            ExprKind::Binary { op: BinaryOp::Equal | BinaryOp::NotEqual, left, right } => {
                for (one, other) in [(left, right), (right, left)] {
                    if let Some(key) = key_read(one) {
                        self.looks_for(key, other);
                    }
                }
            }
            ExprKind::Named { name, value } => self.makes(&name.text, value, held),
            ExprKind::Text(text) if text.contains(' ') => self.sql(text, expr.span),
            ExprKind::Call { func, args } => self.call(expr, func, args, held),
            _ => {}
        }
    }

    fn call(&mut self, expr: &'a Expr, func: &'a Expr, args: &'a [Expr], held: &Held<'a>) {
        if let ExprKind::Field { target, name } = &func.kind {
            let library = match &target.kind {
                ExprKind::Name(n) if checked_module(n, self.program) => n.as_str(),
                _ => "",
            };
            let arg = |i: usize| args.get(i).map(without_name);
            match (library, name.text.as_str()) {
                ("", "get" | "contains" | "remove") => {
                    if let Some((name, arg)) = arg(0).and_then(|a| Some((text_of(a)?, a))) {
                        if key_read(target) == Some("headers") {
                            self.place(Role::Header, name, arg.span, false);
                        } else {
                            self.reads(name, arg.span);
                        }
                    }
                }
                ("page", "element") => {
                    if let Some((tag, arg)) = arg(0).and_then(|a| Some((text_of(a)?, a))) {
                        self.place(Role::Tag, tag, arg.span, true);
                    }
                    self.attributes(arg(2));
                }
                ("page", "with") => self.attributes(arg(1)),
                ("page", "on") => {
                    if let Some((event, arg)) = arg(1).and_then(|a| Some((text_of(a)?, a))) {
                        self.place(Role::Event, event, arg.span, true);
                    }
                }
                ("page", "style") => {
                    if let Some(css) = arg(0).and_then(text_of) {
                        self.words.styles(css);
                    }
                }
                _ => {}
            }
        }
        // What's given for `state` goes with it, and for `key` is one.
        let Some(checked) = self.checked else { return };
        let (params, slots): (Vec<&String>, Vec<usize>) = match checked.calls.get(&key(expr.span)) {
            Some(callee @ (Callee::User(_) | Callee::Module { .. })) => {
                (checked.function(callee).params.iter().collect(), checked.slots(callee, args))
            }
            Some(callee @ (Callee::Type(_) | Callee::ModuleType { .. })) => {
                let Some(made) = checked.type_info(callee) else { return };
                (made.fields.iter().map(|f| &f.name).collect(), (0..args.len()).collect())
            }
            _ => return,
        };
        for (arg, place) in args.iter().zip(slots) {
            let Some(name) = params.get(place) else { continue };
            let value = without_name(arg);
            match (name.as_str(), text_of(value)) {
                ("key", Some(word)) => self.reads(word, value.span),
                _ if matches!(arg.kind, ExprKind::Named { .. }) => {}
                _ => self.makes(name, value, held),
            }
        }
    }

    fn attributes(&mut self, given: Option<&'a Expr>) {
        let Some(Expr { kind: ExprKind::Dict(pairs), .. }) = given else { return };
        for (key, _) in pairs {
            if let Some(name) = text_of(key).filter(|n| !n.contains('-')) {
                // An attribute is read by the browser.
                self.words.keys.looked_for.insert(name.to_string());
                self.place(Role::Attribute, name, key.span, true);
            }
        }
    }

    fn makes(&mut self, key: &str, value: &'a Expr, held: &Held<'a>) {
        match &value.kind {
            ExprKind::Text(word) => {
                self.words.with.entry(key.to_string()).or_default().made.insert(word.clone());
                if key == "class" {
                    for class in word.split(' ') {
                        self.place(Role::Class, class, value.span, true);
                    }
                }
                let role = if key == "tag" { Role::Tag } else { Role::With(key.to_string()) };
                self.place(role, word, value.span, true);
            }
            ExprKind::IfValue { yes, no, .. } => {
                self.makes(key, yes, held);
                self.makes(key, no, held);
            }
            ExprKind::Name(name) => {
                for value in held.get(name.as_str()).into_iter().flatten() {
                    // Only one step: `a = b` and `b = a` would go round.
                    if !matches!(value.kind, ExprKind::Name(_)) {
                        self.makes(key, value, held);
                    }
                }
            }
            _ => {}
        }
    }

    fn looks_for(&mut self, key: &str, value: &Expr) {
        if let ExprKind::Text(word) = &value.kind {
            self.words.with.entry(key.to_string()).or_default().looked_for.insert(word.clone());
            self.place(Role::With(key.to_string()), word, value.span, false);
        }
    }

    /// `state = 'done'` in SQL: after SET it makes one, after WHERE it looks
    /// for one.
    fn sql(&mut self, sql: &str, span: Span) {
        let pieces: Vec<&str> = sql.split('\'').collect();
        // `count(*) AS shown` makes the key "shown".
        let mut before = "";
        for word in sql.split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')')).filter(|w| !w.is_empty()) {
            if before == "AS" && self.ours && word.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
                self.words.keys.made.insert(word.to_string());
                self.place(Role::Key { beside: Vec::new() }, word, span, true);
            }
            before = word;
        }
        let mut asking = true;
        for (i, piece) in pieces.iter().enumerate() {
            if i % 2 == 0 {
                for word in piece.split_whitespace() {
                    match word.to_ascii_uppercase().as_str() {
                        "SET" => asking = false,
                        "WHERE" | "ON" | "SELECT" => asking = true,
                        _ => {}
                    }
                }
                continue;
            }
            let before = pieces[i - 1].trim_end();
            let column = before.strip_suffix('=').or(before.strip_suffix("<>")).map(|b| b.trim_end_matches('!').trim_end());
            let name = column.and_then(|c| c.rsplit(|c: char| !c.is_alphanumeric() && c != '_').next()).filter(|n| !n.is_empty());
            let Some(name) = name.filter(|_| self.ours) else {
                self.words.others.insert(piece.to_string());
                continue;
            };
            let seen = self.words.with.entry(name.to_string()).or_default();
            if asking { &mut seen.looked_for } else { &mut seen.made }.insert(piece.to_string());
            self.place(Role::With(name.to_string()), piece, span, !asking);
        }
    }
}
