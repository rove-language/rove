//! Which type `p.score` is likely to meet.
//!
//! Most names of fields are in one type of a program. When `score` is only
//! in `Player`, `p.score` most likely meets a `Player`, whose second field
//! it is, so the C tests for that type first and reads the field straight
//! from its place:
//!
//! ```text
//! RV v_p_1 = ...;
//! const RvType *v_p_1_is = rv_record_type(v_p_1);
//! rv_field_likely(v_p_1, v_p_1_is, &T_Player, 1, "score", ...)
//! ```
//!
//! It's only a guess. `p` can be a dictionary, or a record from a library
//! this file doesn't use, and then the field is found by its name.
//!
//! The second line is written for a name that's used for two fields or
//! more and never given another value: which type a record has never
//! changes, so C can keep the answer in a register.

use super::*;

/// Where a field most likely is.
#[derive(Debug, Clone)]
pub(super) struct Place {
    /// The C name of its type, like `T_Player`.
    pub(super) c_type: String,
    pub(super) index: usize,
    /// The field takes any number, so a number can go straight in.
    pub(super) takes_numbers: bool,
}

/// Each name that's a field of exactly one type in this file and the
/// libraries it uses.
pub(super) fn find(units: &[Unit], tags: &[String], file_id: usize) -> HashMap<String, Place> {
    let mut places: HashMap<String, Option<Place>> = HashMap::new();
    let mut seen: Vec<usize> = units[file_id].uses.values().copied().collect();
    seen.push(file_id);
    seen.sort_unstable();
    seen.dedup();
    for unit in seen {
        for stmt in &units[unit].program.statements {
            let StmtKind::Type(decl) = &stmt.kind else { continue };
            if decl.dict {
                continue;
            }
            for (index, field) in decl.fields.iter().enumerate() {
                let place = Place {
                    c_type: format!("T_{}{}", tags[unit], c::ident(&decl.name.text)),
                    index,
                    takes_numbers: field.kind.as_ref().is_none_or(|k| k.text == "number" || k.text == "any"),
                };
                places.entry(field.name.text.clone()).and_modify(|p| *p = None).or_insert(Some(place));
            }
        }
    }
    places.into_iter().filter_map(|(name, place)| Some((name, place?))).collect()
}

impl<'a> Gen<'a> {
    /// After a local is made: look up its type, if that's worth it.
    pub(super) fn note_type(&mut self, decl: DeclId, local: &str, out: &mut Code) {
        let Some(fields) = self.captures.fields.get(&decl) else { return };
        let known = fields.iter().filter(|name| self.likely.contains_key(*name)).count();
        if known < 2 || self.captures.replaced.contains(&decl) {
            return;
        }
        out.line(format!("const RvType *{local}_is = rv_record_type({local});"));
        self.typed.insert(decl);
    }

    /// The C for the type that `target` really has. `code` is the C name
    /// that holds its value.
    pub(super) fn its_type(&self, target: &Expr, code: &str) -> String {
        if let ExprKind::Name(name) = &target.kind {
            if let Some(decl) = self.lookup(name).filter(|decl| self.typed.contains(decl)) {
                if self.bindings[&decl].depth == self.depth() {
                    return format!("{}_is", self.place(decl));
                }
            }
        }
        format!("rv_record_type({code})")
    }

    /// `target.name`, where `code` is the C for the target.
    pub(super) fn read_field(&self, target: &Expr, code: &str, name: &Name) -> String {
        let w = self.rw(name.span);
        let field = c::string(&name.text);
        let Some(place) = self.likely.get(&name.text) else {
            return format!("rv_field_get({code}, {field}, {w})");
        };
        let at = format!("&{}, {}, {field}, {w}", place.c_type, place.index);
        if !code.contains(['(', '[', '{']) {
            return format!("rv_field_likely({code}, {}, {at})", self.its_type(target, code));
        }
        format!("({{ RV _of = {code}; rv_field_likely(_of, rv_record_type(_of), {at}); }})")
    }

    /// The same for `target.name = value`, with the target in `_rec`.
    pub(super) fn set_field(&self, target: &Expr, name: &Name, value: &str) -> String {
        let w = self.rw(name.span);
        let field = c::string(&name.text);
        match self.likely.get(&name.text).filter(|place| place.takes_numbers) {
            Some(place) => format!(
                "rv_field_set_likely(_rec, {}, &{}, {}, {field}, {value}, {w});",
                self.its_type(target, "_rec"),
                place.c_type,
                place.index
            ),
            None => format!("rv_field_set(_rec, {field}, {value}, {w});"),
        }
    }
}
