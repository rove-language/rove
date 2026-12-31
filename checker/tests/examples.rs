//! Run the checker over every program in examples/.
//!
//! The programs in examples/ must check cleanly, except the ones in
//! `CHECKER_ERRORS`, whose report must match their .out file exactly.
//! (examples/errors/ also has mistakes that can only be found while the
//! program runs; those must check cleanly too.)

use std::fs;
use std::path::{Path, PathBuf};

use rove_checker::{check_with, Import, Imports};
use rove_reader::read;

const CHECKER_ERRORS: [&str; 16] = [
    "key_not_listed.rv",
    "word_not_listed.rv",
    "or_else_not_needed.rv",
    "let_given.rv",
    "ignored_failure.rv",
    "result_never_read.rv",
    "let_cannot_change.rv",
    "name_typo.rv",
    "needs_too_late.rv",
    "range_down.rv",
    "method_is_builtin.rv",
    "saved_name.rv",
    "setting_typo.rv",
    "task_given_back.rv",
    "text_plus_number.rv",
    "unknown_setting.rv",
];
/// Its report shows several mistakes; `rove test examples` checks it whole.
const SEVERAL_MISTAKES: [&str; 2] = ["several_mistakes.rv", "wrong_kind.rv"];
const READER_ERRORS: [&str; 3] = ["missing_colon.rv", "if_without_else.rv", "task_without_call.rv"];
/// Programs that use libraries written in Rove, which need the whole
/// loader: `rove test examples` checks them.
const USE_ROVE_LIBRARIES: [&str; 2] = ["checker.rv", "pretending.rv"];
/// This test gives every program every built-in library, as if each were
/// used; these are about a missing `use`, so `rove test examples` checks them.
const NEED_REAL_USES: [&str; 1] = ["missing_use.rv"];

fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples")
}

fn rove_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rv"))
        .collect();
    files.sort();
    files
}

#[test]
fn examples_check_as_expected() {
    for dir in [examples_dir(), examples_dir().join("errors")] {
        for path in rove_files(&dir) {
            let name = path.file_name().unwrap().to_str().unwrap();
            if READER_ERRORS.contains(&name)
                || USE_ROVE_LIBRARIES.contains(&name)
                || NEED_REAL_USES.contains(&name)
                || SEVERAL_MISTAKES.contains(&name)
            {
                continue;
            }
            let source = fs::read_to_string(&path).unwrap();
            let mut program = read(&source).unwrap();
            let lowered = rove_reader::lower::lower(&mut program);
            let imports: Imports = rove_library::catalog::MODULES
                .iter()
                .map(|m| (m.name.to_string(), Import::Builtin(m)))
                .collect();
            let result = lowered.and_then(|_| check_with(&program, &imports));
            if CHECKER_ERRORS.contains(&name) {
                let err = result.expect_err(name);
                let expected = fs::read_to_string(path.with_extension("out")).unwrap();
                assert_eq!(err.report(name, &source), expected.trim_end(), "report for {name}");
            } else if let Err(err) = result {
                panic!("{name} should check cleanly, but:\n{}", err.report(name, &source));
            }
        }
    }
}
