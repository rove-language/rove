//! A program compiled a file at a time.
//!
//! A program can be many files and packages, and after an edit nearly all
//! of them are the same as before. So each is compiled to an object of its
//! own, kept in the cache as `file-....o`, several at once. The translator
//! puts everything a file does together, after a mark (FILE_MARK).
//!
//! What one file needs from another is a header: its types and a line for
//! each function and variable. An object's name comes from everything it was
//! made from: its own C, those headers, and the C headers its `use c` lines
//! name. So changing the inside of a function compiles one file again, and
//! changing which functions there are also compiles the files that use them.
//!
//! `rove run` and `rove test` compile a long file in parts, at the same time.
//! `rove build` only does that with a very long one, and makes the parts big:
//! a program runs a little faster when the C compiler sees a whole file.
//!
//! A C header can keep something in a variable, and there may only be one of
//! it. So the C a program brings along is compiled in one place, and files
//! that use the same header are a group: whole, or in parts that share it.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::SystemTime;

use rove_translator::{CODE_MARK, FILE_MARK};

use crate::compile::own_headers;
use crate::pieces::{quietly, runtime_objects, split, split_by_size, With, QUICK};

struct File<'a> {
    /// What its names in C start with, like `harbor__`.
    tag: &'a str,
    /// The headers it uses, and what it calls from them.
    c: &'a str,
    code: &'a str,
    /// What another file needs from it, and the rest.
    header: String,
    body: String,
}

pub struct Files<'a> {
    /// The marks that say where headers are.
    marks: &'a str,
    /// The lines of every file, for error reports.
    lines: &'a str,
    /// Every file before the ones that use it. The program itself is last.
    files: Vec<File<'a>>,
}

/// Something to compile, and what to call it.
struct Job {
    text: String,
    object: PathBuf,
}

impl<'a> Files<'a> {
    /// None when the program is only one file.
    pub fn of(marks: &'a str, program: &'a str) -> Option<Files<'a>> {
        let mark = format!("\n{FILE_MARK}");
        let mut parts = program.split(mark.as_str());
        let lines = parts.next()?;
        let mut files = Vec::new();
        for part in parts {
            let (tag, rest) = part.split_once(" */\n")?;
            let (c, code) = rest.split_once(CODE_MARK)?;
            files.push(File { tag, c, code, header: String::new(), body: String::new() });
        }
        let last = files.len().checked_sub(1)?;
        for file in &mut files[..last] {
            let (header, body) = split(file.code);
            // How many texts a file holds is nobody else's business.
            let texts = format!("extern RV L{}[", file.tag);
            file.header = header
                .lines()
                .map(|l| if l.starts_with(&texts) { format!("{texts}];\n") } else { format!("{l}\n") })
                .collect();
            file.body = body;
        }
        Some(Files { marks, lines, files })
    }

    /// Different for every version of the libraries.
    pub fn hash(&self, pieces: &Path, with: &With) -> u64 {
        let mut hasher = DefaultHasher::new();
        (pieces, with.folders).hash(&mut hasher);
        for file in &self.files[..self.files.len() - 1] {
            (file.c, file.code).hash(&mut hasher);
        }
        hasher.finish()
    }

    /// Which files are compiled together: usually each on its own. The one
    /// with the program is last.
    fn groups(&self) -> Vec<Vec<usize>> {
        let headers: Vec<HashSet<String>> = self
            .files
            .iter()
            .map(|file| {
                let own = self.headers_of(file.c).into_iter().map(|p| p.display().to_string());
                own.chain(file.c.lines().filter(|l| l.starts_with("#include")).map(String::from)).collect()
            })
            .collect();
        let mut groups: Vec<Vec<usize>> = Vec::new();
        for i in 0..self.files.len() {
            let shares = |group: &Vec<usize>| group.iter().any(|&j| !headers[i].is_disjoint(&headers[j]));
            let (with, without): (Vec<_>, Vec<_>) = groups.into_iter().partition(shares);
            groups = without;
            let mut joined: Vec<usize> = with.concat();
            joined.push(i);
            joined.sort();
            groups.push(joined);
        }
        groups
    }

    fn headers_of(&self, c: &str) -> Vec<PathBuf> {
        if c.is_empty() { Vec::new() } else { own_headers(&format!("{}{c}", self.marks)) }
    }

    /// The C for one group, in the parts it's compiled in. The program's
    /// own last part is the last one.
    fn parts(&self, group: &[usize], uses: &[HashSet<usize>], flags: &[&str]) -> Vec<String> {
        let long = if flags == QUICK { LONG } else { VERY_LONG };
        let lines: usize = group.iter().map(|&i| self.files[i].code.lines().count()).sum();
        if flags == QUICK || lines > 2 * long {
            if let Some(parts) = self.split_group(group, uses, long) {
                return parts;
            }
        }
        vec![self.text(group, uses)]
    }

    /// A group in parts of about `long` lines. None when it's as well whole.
    fn split_group(&self, group: &[usize], uses: &[HashSet<usize>], long: usize) -> Option<Vec<String>> {
        let mut parts = Vec::new();
        let all_c: String = group.iter().map(|&i| self.files[i].c).collect();
        if !all_c.trim().is_empty() {
            parts.push(self.c_in_one_place(&all_c)?);
        }
        for &i in group {
            let needed = self.needed(&[i], uses);
            let mut before = ways_to_c(self.files[i].c);
            for (_, file) in self.files.iter().enumerate().filter(|(j, _)| *j != i && needed.contains(j)) {
                before.push_str(&file.header);
            }
            parts.extend(split_by_size(self.files[i].code, long).into_iter().map(|body| format!("{before}{body}")));
        }
        if group.contains(&(self.files.len() - 1)) {
            // Only main needs the lines, and it's at the end.
            let end = parts.pop().unwrap_or_default();
            parts.push(format!("{}\n{end}", self.lines));
        }
        (parts.len() > 1).then_some(parts)
    }

    /// The C that comes with a program, by itself. A C header can keep
    /// something in a variable, and every part that includes it would have its
    /// own. So only the functions in here are ever called: it says where they
    /// are, and the other parts take the header just for its types (ways_to_c).
    /// None when a header does something by itself as the program starts.
    fn c_in_one_place(&self, c: &str) -> Option<String> {
        let by_itself = |path: PathBuf| fs::read_to_string(path).is_ok_and(|text| text.contains("constructor"));
        if self.headers_of(c).into_iter().any(by_itself) {
            return None;
        }
        let mut text = c.to_string();
        let mut said = HashSet::new();
        for name in c_functions(c).filter(|&name| said.insert(name)) {
            text.push_str(&format!("__typeof__(&{name}) rv_way_{name} = &{name};\n"));
        }
        Some(text)
    }

    /// The files whose headers a group needs.
    fn needed(&self, group: &[usize], uses: &[HashSet<usize>]) -> HashSet<usize> {
        let mut needed: HashSet<usize> = HashSet::new();
        // A header can name things from other headers, so theirs come too.
        let mut to_do: Vec<usize> = group.iter().flat_map(|&i| uses[i].iter().copied()).collect();
        while let Some(i) = to_do.pop() {
            if needed.insert(i) {
                to_do.extend(names_in(&self.files[i].header, &self.files));
            }
        }
        needed
    }

    /// The C for one group: its own files, and the headers of those it uses.
    fn text(&self, group: &[usize], uses: &[HashSet<usize>]) -> String {
        let last = self.files.len() - 1;
        let needed = self.needed(group, uses);
        let mut text = String::new();
        if group.contains(&last) {
            text.push_str(self.lines);
            text.push('\n');
        }
        for &i in group {
            text.push_str(self.files[i].c);
        }
        for (i, file) in self.files.iter().enumerate() {
            if i == last && group.contains(&i) {
                text.push_str(file.code);
            } else if group.contains(&i) {
                text.push_str(&file.body);
            } else if needed.contains(&i) {
                text.push_str(&file.header);
            }
        }
        text
    }

    /// False means it didn't work, and the program should be compiled whole.
    pub fn compile(&self, output: &Path, pieces: &Path, with: &With) -> bool {
        let uses: Vec<HashSet<usize>> = self.files.iter().map(|f| names_in(f.code, &self.files)).collect();
        let groups = self.groups();
        let mut kept = Vec::new();
        let mut jobs = Vec::new();
        let mut program = String::new();
        for (at, group) in groups.iter().enumerate() {
            let mut parts = self.parts(group, &uses, with.flags);
            if at + 1 == groups.len() {
                // Its last part is nearly always new, so it isn't kept.
                program = parts.pop().unwrap_or_default();
            }
            for text in parts {
                let mut hasher = DefaultHasher::new();
                (pieces, with.folders, &text).hash(&mut hasher);
                for header in group.iter().flat_map(|&i| self.headers_of(self.files[i].c)) {
                    fs::read(header).ok().hash(&mut hasher);
                }
                let object = with.cache.join(format!("file-{:016x}.o", hasher.finish()));
                if !is_kept(&object) {
                    jobs.push(Job { text, object: object.clone() });
                }
                kept.push(object);
            }
        }
        if jobs.is_empty() {
            return crate::pieces::one_file(&program, output, pieces, with, &kept);
        }
        let own = beside(output, "-program.o");
        jobs.push(Job { text: program, object: own.clone() });
        // The longest first, so none is left to finish alone at the end.
        jobs.sort_by_key(|job| std::cmp::Reverse(job.text.len()));
        let done = compile_all(&jobs, output, pieces, with)
            && quietly(
                Command::new(with.cc)
                    .arg("-o")
                    .arg(output)
                    .arg(&own)
                    .args(&kept)
                    .args(runtime_objects(pieces))
                    .args(with.links)
                    .args(["-lm", "-lpthread"]),
            );
        let _ = fs::remove_file(own);
        done
    }
}

/// Is this object there already? Then mark it as used, so cleaning keeps it.
fn is_kept(object: &Path) -> bool {
    let Ok(file) = fs::File::options().append(true).open(object) else { return false };
    let _ = file.set_modified(SystemTime::now());
    true
}

/// The C functions a file's `c fn` lines name.
fn c_functions(c: &str) -> impl Iterator<Item = &str> {
    c.lines().filter_map(|l| l.strip_prefix("/* rove-cfn: ")?.split(' ').next())
}

/// A file's headers, with its C functions called where they are for everyone.
fn ways_to_c(c: &str) -> String {
    let mut text = c.to_string();
    for name in c_functions(c) {
        text.push_str(&format!("extern __typeof__(&{name}) rv_way_{name};\n#define {name} (*rv_way_{name})\n"));
    }
    text
}

/// Lines of C that are compiled as one, when a file has more.
const LONG: usize = 1000;
/// The same for `rove build`.
const VERY_LONG: usize = 3500;

/// The files whose names turn up in some C. Every name from another file has
/// that file's tag in it, like `fn_harbor__serve`.
fn names_in(code: &str, files: &[File]) -> HashSet<usize> {
    let mut starts: HashSet<&str> = HashSet::new();
    for (at, _) in code.match_indices("__") {
        let before = &code[..at];
        let from = before.rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).map_or(0, |i| i + 1);
        starts.insert(&code[from..at + 2]);
    }
    let named = |tag: &str| !tag.is_empty() && starts.iter().any(|s| s.ends_with(tag));
    (0..files.len()).filter(|&i| named(files[i].tag)).collect()
}

/// Compile everything, as many at once as this computer has processors.
fn compile_all(jobs: &[Job], output: &Path, pieces: &Path, with: &With) -> bool {
    let (next, failed) = (AtomicUsize::new(0), AtomicBool::new(false));
    let work = || {
        while let Some((i, job)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, jobs.get(i)?))) {
            if failed.load(Ordering::Relaxed) || !compile_one(i, job, output, pieces, with) {
                failed.store(true, Ordering::Relaxed);
            }
        }
    };
    let at_once = std::thread::available_parallelism().map_or(1, |n| n.get()).min(jobs.len());
    std::thread::scope(|scope| {
        for _ in 1..at_once {
            scope.spawn(work);
        }
        work();
    });
    !failed.load(Ordering::Relaxed)
}

/// What's being compiled right now. `rove test` builds many programs side by
/// side, and they often need the same file: it's made once, and there are
/// never more C compilers at work than processors.
static MAKING: (Mutex<Vec<PathBuf>>, Condvar) = (Mutex::new(Vec::new()), Condvar::new());

fn compile_one(i: usize, job: &Job, output: &Path, pieces: &Path, with: &With) -> bool {
    let most = std::thread::available_parallelism().map_or(1, |n| n.get());
    let (making, freed) = &MAKING;
    let mut now = making.lock().unwrap_or_else(PoisonError::into_inner);
    while now.len() >= most || now.contains(&job.object) {
        now = freed.wait(now).unwrap_or_else(PoisonError::into_inner);
    }
    if is_kept(&job.object) {
        return true;
    }
    now.push(job.object.clone());
    drop(now);
    let done = make_object(i, job, output, pieces, with);
    making.lock().unwrap_or_else(PoisonError::into_inner).retain(|object| *object != job.object);
    freed.notify_all();
    done
}

/// It is made under a temporary name first, so another `rove run` at the same
/// moment never sees half of one.
fn make_object(i: usize, job: &Job, output: &Path, pieces: &Path, with: &With) -> bool {
    let id = crate::compile::own_id();
    let (source, object) = (beside(output, &format!("-{id}-{i}.c")), beside(&job.object, &format!("-{id}")));
    let done = fs::write(&source, &job.text).is_ok()
        && quietly(
            Command::new(with.cc)
                .args(with.flags)
                .args(with.folders)
                .arg("-include")
                .arg(pieces.join("runtime.h"))
                .arg("-c")
                .arg("-o")
                .arg(&object)
                .arg(&source),
        )
        && fs::rename(&object, &job.object).is_ok();
    let _ = fs::remove_file(&source);
    if !done {
        let _ = fs::remove_file(&object);
    }
    done
}

fn beside(path: &Path, end: &str) -> PathBuf {
    PathBuf::from(format!("{}{end}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(own_c: &str) -> String {
        let file = |tag: &str, c: &str, code: &str| format!("\n{FILE_MARK}{tag} */\n{c}{CODE_MARK}{code}");
        format!(
            "lines{}{}{}",
            file("a__", "#include \"a.h\"\n", "static RV La__[3];\nstatic RV fn_a__x(void) {\n    return La__[0];\n}\n"),
            file("b__", "", "static RV Lb__[1];\nstatic RV fn_b__y(void) {\n    return fn_a__x();\n}\n"),
            file("", own_c, "static RV L[1];\nint main(void) { fn_b__y(); }\n"),
        )
    }

    #[test]
    fn each_file_gets_the_headers_it_needs() {
        let text = program("");
        let files = Files::of("", &text).unwrap();
        assert_eq!(files.groups(), [vec![0], vec![1], vec![2]]);
        let uses: Vec<_> = files.files.iter().map(|f| names_in(f.code, &files.files)).collect();
        assert_eq!(files.text(&[0], &uses), "#include \"a.h\"\nRV La__[3];\nRV fn_a__x(void) {\n    return La__[0];\n}\n");
        let b = files.text(&[1], &uses);
        assert!(b.contains("extern RV La__[];\nRV fn_a__x(void);\nRV Lb__[1];"), "{b}");
        assert!(!files.text(&[2], &uses).contains("fn_a__x"));
    }

    #[test]
    fn files_that_share_a_header_stay_together() {
        let text = program("#include \"a.h\"\n");
        assert_eq!(Files::of("", &text).unwrap().groups(), [vec![1], vec![0, 2]]);
        assert!(Files::of("", "no marks").is_none());
    }
}
