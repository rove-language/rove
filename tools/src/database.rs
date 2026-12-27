//! An empty database with a project's tables, to ask whether its SQL fits
//! them. It's only in memory, and SQLite itself does the asking, so nothing
//! here has to understand SQL. Where SQLite isn't on the computer, or the
//! tables can't be told from the project's files, there is no database, and
//! nothing is said.

use std::collections::BTreeSet;
use std::path::Path;

use crate::project::{closest, Holds};

/// In SQL, for a part that's only known later, like `{which}` in
/// "... WHERE {which}". It fits where a value or a condition can be, so a
/// part that's something else, like a table, makes SQL that can't be read,
/// and nothing is said about that.
pub const UNKNOWN: &str = "(7083197 || 0)";

pub struct Database {
    sqlite: sqlite::Connection,
    tables: BTreeSet<String>,
    columns: Vec<(String, Option<Holds>)>,
}

impl Database {
    /// `folders`: the ones given to cellar.grow. `tables`: SQL in the
    /// program that makes some.
    pub fn of(beside: &Path, folders: &BTreeSet<&str>, tables: &[&str]) -> Option<Database> {
        let mut steps = Vec::new();
        for folder in folders {
            let entries = std::fs::read_dir(beside.join(folder)).ok()?;
            let mut files: Vec<_> =
                entries.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|e| e == "sql")).collect();
            files.sort();
            for path in files {
                steps.push(std::fs::read_to_string(path).ok()?);
            }
        }
        steps.extend(tables.iter().map(|sql| sql.to_string()));
        if steps.is_empty() {
            return None;
        }
        let mut sqlite = sqlite::Connection::open()?;
        for step in &steps {
            // Only what makes tables: rows don't matter, and nothing here
            // may reach a file.
            sqlite.run(step, |sql| ["create", "alter", "drop"].contains(&first_word(sql).as_str())).ok()?;
        }
        let tables: BTreeSet<String> =
            sqlite.rows("SELECT name, '' FROM sqlite_master WHERE type IN ('table', 'view')").into_iter().map(|r| r.0).collect();
        let columns = sqlite
            .rows("SELECT c.name, c.type FROM sqlite_master m, pragma_table_info(m.name) c WHERE m.type = 'table'")
            .into_iter()
            .map(|(name, kind)| (name, holds(&kind)))
            .collect();
        Some(Database { sqlite, tables, columns })
    }

    pub fn columns(&self) -> Vec<(String, Option<Holds>)> {
        self.columns.clone()
    }

    /// The columns a query gives, if it can be read. Two with the same name
    /// get a number, the way cellar does it.
    pub fn gives(&mut self, sql: &str) -> Option<Vec<(String, Option<Holds>)>> {
        let mut columns: Vec<(String, Option<Holds>)> = Vec::new();
        for (name, kind) in self.sqlite.gives(sql)? {
            let taken = |name: &str| columns.iter().any(|c| c.0 == name);
            let name = if taken(&name) { (2..).map(|n| format!("{name}_{n}")).find(|n| !taken(n))? } else { name };
            columns.push((name, holds(&kind)));
        }
        if columns.iter().any(|c| c.0.contains(UNKNOWN)) {
            return None;
        }
        (!columns.is_empty()).then_some(columns)
    }

    /// What's wrong with some SQL, if anything is.
    pub fn trouble(&mut self, sql: &str) -> Option<Trouble> {
        let says = self.sqlite.prepare(sql).err()?;
        let columns = || self.columns.iter().map(|c| c.0.clone()).collect::<BTreeSet<_>>();
        if let Some(name) = says.strip_prefix("no such column: ") {
            let last = name.rsplit('.').next().unwrap_or(name);
            let message = format!("the database has no column called \"{name}\" here.");
            return Some(Trouble { message, name: name.to_string(), near: closest(last, &columns()) });
        }
        if let Some((_, name)) = says.split_once(" has no column named ") {
            let message = format!("this table has no column called \"{name}\".");
            return Some(Trouble { message, name: name.to_string(), near: closest(name, &columns()) });
        }
        if sql.contains(UNKNOWN) && !says.starts_with("no such function: ") {
            return None;
        }
        if let Some(name) = says.strip_prefix("no such table: ") {
            // It can be made somewhere this doesn't look, unless it's no name.
            let near = closest(name, &self.tables);
            if near.is_none() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                return None;
            }
            let message = format!("the database has no table called \"{name}\".");
            return Some(Trouble { message, name: name.to_string(), near });
        }
        if let Some(name) = says.strip_prefix("no such function: ") {
            // Another SQLite can have more of them.
            let near = Some(closest(name, &FUNCTIONS.split(' ').map(str::to_string).collect())?);
            let message = format!("SQLite has no function called \"{name}\".");
            return Some(Trouble { message, name: name.to_string(), near });
        }
        if says.ends_with("syntax error") || says == "incomplete input" {
            let name = says.split('"').nth(1).unwrap_or_default().to_string();
            return Some(Trouble { message: format!("SQLite can't read this SQL: {says}."), name, near: None });
        }
        None
    }
}

/// SQLite's own functions that programs use most.
const FUNCTIONS: &str = "abs avg changes char coalesce concat count date datetime dense_rank exp first_value floor format \
group_concat hex highlight ifnull iif instr json json_array json_each json_extract json_group_array json_group_object \
json_object julianday last_insert_rowid last_value length like lower ltrim match max min nullif printf quote random rank \
replace round row_number rtrim sign snippet sqrt strftime string_agg substr substring sum time total trim typeof unicode \
unixepoch upper";

/// Something wrong with some SQL.
pub struct Trouble {
    pub message: String,
    /// The word it's about, or "".
    pub name: String,
    /// What that most likely should be.
    pub near: Option<String>,
}

/// SQL that makes or changes tables.
pub fn makes_tables(sql: &str) -> bool {
    ["create", "alter"].contains(&first_word(sql).as_str()) && sql.contains(' ') && sql.to_lowercase().contains("table")
}

fn first_word(sql: &str) -> String {
    let mut rest = sql.trim_start();
    while let Some(comment) = rest.strip_prefix("--") {
        rest = comment.split_once('\n').map_or("", |(_, after)| after).trim_start();
    }
    rest.chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_lowercase()
}

/// What a column made with this kind holds.
fn holds(kind: &str) -> Option<Holds> {
    let kind = kind.to_uppercase();
    if kind.contains("INT") || kind.contains("REAL") || kind.contains("NUM") {
        Some(Holds::Number)
    } else if kind.contains("TEXT") || kind.contains("CHAR") {
        Some(Holds::Text)
    } else {
        None
    }
}

/// SQLite, loaded from the computer when it's there.
#[cfg(unix)]
mod sqlite {
    use std::ffi::{c_char, c_int, c_void, CStr, CString};

    extern "C" {
        fn dlopen(name: *const c_char, how: c_int) -> *mut c_void;
        fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    type Prepare =
        unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int;

    pub struct Connection {
        db: *mut c_void,
        close: unsafe extern "C" fn(*mut c_void) -> c_int,
        prepare: Prepare,
        step: unsafe extern "C" fn(*mut c_void) -> c_int,
        finalize: unsafe extern "C" fn(*mut c_void) -> c_int,
        column_text: unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char,
        column_count: unsafe extern "C" fn(*mut c_void) -> c_int,
        column_name: unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char,
        /// Not in every SQLite.
        column_kind: Option<unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char>,
        errmsg: unsafe extern "C" fn(*mut c_void) -> *const c_char,
    }

    #[cfg(target_os = "macos")]
    const NAMES: [&str; 2] = ["/usr/lib/libsqlite3.dylib", "libsqlite3.dylib"];
    #[cfg(not(target_os = "macos"))]
    const NAMES: [&str; 2] = ["libsqlite3.so.0", "libsqlite3.so"];

    /// Steps SQLite may take before a statement is given up on.
    const ENOUGH: c_int = 10_000_000;

    unsafe extern "C" fn give_up(_: *mut c_void) -> c_int {
        1
    }

    impl Connection {
        pub fn open() -> Option<Connection> {
            // SAFETY: each name is a function SQLite has had, with these
            // values, since version 3.3.9, and one that isn't there gives
            // None before anything is called.
            unsafe {
                let library = NAMES.iter().find_map(|name| {
                    let library = dlopen(CString::new(*name).ok()?.as_ptr(), 2);
                    (!library.is_null()).then_some(library)
                })?;
                let find = |name: &str| {
                    let found = dlsym(library, CString::new(name).ok()?.as_ptr());
                    (!found.is_null()).then_some(found)
                };
                let open: unsafe extern "C" fn(*const c_char, *mut *mut c_void) -> c_int =
                    std::mem::transmute(find("sqlite3_open")?);
                let progress: unsafe extern "C" fn(
                    *mut c_void,
                    c_int,
                    unsafe extern "C" fn(*mut c_void) -> c_int,
                    *mut c_void,
                ) = std::mem::transmute(find("sqlite3_progress_handler")?);
                let mut made = Connection {
                    db: std::ptr::null_mut(),
                    close: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void) -> c_int>(find("sqlite3_close")?),
                    prepare: std::mem::transmute::<*mut c_void, Prepare>(find("sqlite3_prepare_v2")?),
                    step: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void) -> c_int>(find("sqlite3_step")?),
                    finalize: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void) -> c_int>(find("sqlite3_finalize")?),
                    column_text: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char>(
                        find("sqlite3_column_text")?,
                    ),
                    column_count: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void) -> c_int>(find("sqlite3_column_count")?),
                    column_name: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char>(
                        find("sqlite3_column_name")?,
                    ),
                    column_kind: find("sqlite3_column_decltype").map(|found| {
                        std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char>(found)
                    }),
                    errmsg: std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut c_void) -> *const c_char>(find("sqlite3_errmsg")?),
                };
                if open(c":memory:".as_ptr(), &mut made.db) != 0 {
                    return None;
                }
                progress(made.db, ENOUGH, give_up, std::ptr::null_mut());
                Some(made)
            }
        }

        /// The first statement in `sql`, and where the rest starts.
        fn first(&mut self, sql: &CStr) -> Result<(*mut c_void, usize), String> {
            let mut statement = std::ptr::null_mut();
            let mut tail = std::ptr::null();
            // SAFETY: `sql` ends in a zero and outlives the call, and tail
            // points into it.
            unsafe {
                if (self.prepare)(self.db, sql.as_ptr(), -1, &mut statement, &mut tail) != 0 {
                    return Err(CStr::from_ptr((self.errmsg)(self.db)).to_string_lossy().into_owned());
                }
                Ok((statement, tail.offset_from(sql.as_ptr()) as usize))
            }
        }

        /// Would this run? Nothing does.
        pub fn prepare(&mut self, sql: &str) -> Result<(), String> {
            let sql = CString::new(sql).map_err(|_| String::new())?;
            let (statement, _) = self.first(&sql)?;
            // SAFETY: from sqlite3_prepare_v2; finalizing NULL is fine.
            unsafe { (self.finalize)(statement) };
            Ok(())
        }

        /// The name of each column this would give, and the kind its table
        /// says it is, or "".
        pub fn gives(&mut self, sql: &str) -> Option<Vec<(String, String)>> {
            let sql = CString::new(sql).ok()?;
            let (statement, _) = self.first(&sql).ok()?;
            if statement.is_null() {
                return None;
            }
            // SAFETY: the text is copied before the statement goes.
            unsafe {
                let text = |text: *const c_char| {
                    if text.is_null() { String::new() } else { CStr::from_ptr(text).to_string_lossy().into_owned() }
                };
                let columns = (0..(self.column_count)(statement))
                    .map(|n| (text((self.column_name)(statement, n)), self.column_kind.map_or(String::new(), |kind| text(kind(statement, n)))))
                    .collect();
                (self.finalize)(statement);
                Some(columns)
            }
        }

        /// Run each statement that `may` says yes to.
        pub fn run(&mut self, sql: &str, may: impl Fn(&str) -> bool) -> Result<(), String> {
            let mut rest = sql.to_string();
            while !rest.trim().is_empty() {
                let text = CString::new(rest.as_str()).map_err(|_| String::new())?;
                let (statement, end) = self.first(&text)?;
                if statement.is_null() {
                    // Only a comment or a stray ; was left.
                    if end == 0 || end >= rest.len() {
                        break;
                    }
                } else {
                    // SAFETY: a statement from sqlite3_prepare_v2, finalized once.
                    let how = unsafe {
                        let how = if may(&rest[..end]) { (self.step)(statement) } else { 101 };
                        (self.finalize)(statement);
                        how
                    };
                    if how != 101 && how != 100 {
                        return Err("a table couldn't be made".into());
                    }
                }
                rest = rest[end..].to_string();
            }
            Ok(())
        }

        /// The first two columns of each row.
        pub fn rows(&mut self, sql: &str) -> Vec<(String, String)> {
            let mut out = Vec::new();
            let Ok(sql) = CString::new(sql) else { return out };
            let Ok((statement, _)) = self.first(&sql) else { return out };
            // SAFETY: the text is copied before the next step.
            unsafe {
                let text = |n| {
                    let text = (self.column_text)(statement, n);
                    if text.is_null() { String::new() } else { CStr::from_ptr(text).to_string_lossy().into_owned() }
                };
                while (self.step)(statement) == 100 {
                    out.push((text(0), text(1)));
                }
                (self.finalize)(statement);
            }
            out
        }
    }

    impl Drop for Connection {
        fn drop(&mut self) {
            // SAFETY: opened once, closed once.
            unsafe { (self.close)(self.db) };
        }
    }
}

#[cfg(not(unix))]
mod sqlite {
    pub struct Connection;

    impl Connection {
        pub fn open() -> Option<Connection> {
            None
        }
        pub fn prepare(&mut self, _: &str) -> Result<(), String> {
            Ok(())
        }
        pub fn gives(&mut self, _: &str) -> Option<Vec<(String, String)>> {
            None
        }
        pub fn run(&mut self, _: &str, _: impl Fn(&str) -> bool) -> Result<(), String> {
            Ok(())
        }
        pub fn rows(&mut self, _: &str) -> Vec<(String, String)> {
            Vec::new()
        }
    }
}
