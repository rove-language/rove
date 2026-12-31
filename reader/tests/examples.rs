//! Run the reader over every program in examples/.
//!
//! Most examples, including most in examples/errors/, are valid code that
//! only fails once it runs, so the reader should accept them. The ones the
//! reader itself should reject are listed in `READER_ERRORS`, and their
//! report must match the .out file word for word.

use std::fs;
use std::path::{Path, PathBuf};

use rove_reader::read;
use rove_reader::show::show_program;

const READER_ERRORS: [&str; 3] = ["missing_colon.rv", "if_without_else.rv", "task_without_call.rv"];

fn rove_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|err| panic!("can't read {}: {err}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rv"))
        .collect();
    files.sort();
    files
}

fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples")
}

#[test]
fn every_example_reads() {
    let mut checked = 0;
    for dir in [examples_dir(), examples_dir().join("errors")] {
        for path in rove_files(&dir) {
            let name = path.file_name().unwrap().to_str().unwrap();
            if READER_ERRORS.contains(&name) {
                continue;
            }
            let source = fs::read_to_string(&path).unwrap();
            if let Err(err) = read(&source) {
                panic!("{name} should read cleanly, but:\n{}", err.report(name, &source));
            }
            checked += 1;
        }
    }
    assert!(checked >= 10, "only found {checked} examples; is examples/ missing?");
}

#[test]
fn reader_errors_match_their_out_files() {
    for name in READER_ERRORS {
        let path = examples_dir().join("errors").join(name);
        let source = fs::read_to_string(&path).unwrap();
        let expected = fs::read_to_string(path.with_extension("out")).unwrap();
        let err = read(&source).expect_err(name);
        assert_eq!(err.report(name, &source), expected.trim_end(), "report for {name}");
    }
}

/// Printing a tree and reading it back should give the same tree.
#[test]
fn printing_round_trips() {
    for path in rove_files(&examples_dir()) {
        let source = fs::read_to_string(&path).unwrap();
        let once = show_program(&read(&source).unwrap());
        let twice = match read(&once) {
            Ok(program) => show_program(&program),
            Err(err) => {
                panic!("printed {} can't be read back:\n{}", path.display(), err.report("printed", &once))
            }
        };
        assert_eq!(once, twice, "{}", path.display());
    }
}
