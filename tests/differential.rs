//! Differential test against the original Python implementation.
//!
//! `tests/corpus.tsv` is produced by `tools/gen_corpus.py`, which executes
//! `source-original/semantic_version/base.py` and records what it actually does.
//! These tests assert the Rust port reproduces that recorded behavior, so the
//! oracle is upstream itself rather than anyone's reading of it.
//!
//! Regenerate with:
//!   python tools/gen_corpus.py ../source-original tests/corpus.tsv

use semantic_version::{Field, ParseError, Version};

const CORPUS: &str = include_str!("corpus.tsv");

/// Parse inputs where the Rust port is *known* to differ from Python, with the
/// exact divergence asserted. Listed in CHANGELOG.md as X2 and X3.
///
/// Each entry is (input, python_kind, rust_kind). A entry that stops diverging
/// fails the test, so this list cannot silently rot.
const KNOWN_DIVERGENCES: &[(&str, &str, &str)] = &[
    // X2: Python's `\d` and str.isdigit() accept non-ASCII digits.
    ("\u{661}.\u{662}.\u{663}", "OK", "Invalid"),
    // X3: Python ints are unbounded; major/minor/patch are u64 here.
    ("18446744073709551616.0.0", "OK", "NumericOverflow"),
    ("99999999999999999999999999.0.0", "OK", "NumericOverflow"),
];

fn unhex(s: &str) -> String {
    let bytes: Vec<u8> = s
        .as_bytes()
        .chunks(2)
        .map(|c| {
            u8::from_str_radix(std::str::from_utf8(c).expect("hex is ascii"), 16)
                .expect("valid hex byte")
        })
        .collect();
    String::from_utf8(bytes).expect("corpus strings are utf-8")
}

/// Collapse a `ParseError` to the same tag `gen_corpus.py` derives from
/// upstream's `ValueError` message.
fn kind_tag(err: &ParseError) -> &'static str {
    match err {
        ParseError::Empty => "Empty",
        ParseError::InvalidVersionString(_) => "Invalid",
        ParseError::LeadingZero {
            field: Field::Major,
            ..
        } => "LeadingZeroMajor",
        ParseError::LeadingZero {
            field: Field::Minor,
            ..
        } => "LeadingZeroMinor",
        ParseError::LeadingZero {
            field: Field::Patch,
            ..
        } => "LeadingZeroPatch",
        // base.py raises the same message for both sections, so they share a tag.
        ParseError::EmptyIdentifier { .. } => "EmptyIdentifier",
        ParseError::LeadingZeroIdentifier { .. } => "LeadingZeroIdentifier",
        // No upstream equivalent; only ever expected via KNOWN_DIVERGENCES.
        ParseError::NumericOverflow { .. } => "NumericOverflow",
    }
}

/// Every parse outcome matches upstream: the same accept/reject decision, the
/// same error kind when rejected, and the same `str()` when accepted.
#[test]
fn differential_parse_matches_python() {
    let mut mismatches: Vec<String> = Vec::new();
    let mut checked = 0usize;
    let mut divergences_seen = 0usize;

    for line in CORPUS.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.first() != Some(&"P") {
            continue;
        }
        let input = unhex(cols[1]);
        let py_kind = cols[2];
        let py_str = unhex(cols[3]);

        let (rust_kind, rust_str) = match Version::parse(&input) {
            Ok(v) => ("OK", v.to_string()),
            Err(e) => (kind_tag(&e), String::new()),
        };

        if let Some((_, expect_py, expect_rust)) =
            KNOWN_DIVERGENCES.iter().find(|(i, _, _)| *i == input)
        {
            divergences_seen += 1;
            assert_eq!(
                (py_kind, rust_kind),
                (*expect_py, *expect_rust),
                "known divergence for {:?} changed; update CHANGELOG.md",
                input
            );
            continue;
        }

        checked += 1;
        if rust_kind != py_kind {
            mismatches.push(format!(
                "{:?}: python={} rust={}",
                input, py_kind, rust_kind
            ));
        } else if rust_kind == "OK" && rust_str != py_str {
            mismatches.push(format!(
                "{:?}: python str={:?} rust str={:?}",
                input, py_str, rust_str
            ));
        }
    }

    assert!(checked > 0, "corpus contained no parse rows");
    assert_eq!(
        divergences_seen,
        KNOWN_DIVERGENCES.len(),
        "a KNOWN_DIVERGENCES entry is missing from the corpus"
    );
    assert!(
        mismatches.is_empty(),
        "{} of {} parse cases diverged from Python:\n{}",
        mismatches.len(),
        checked,
        mismatches.join("\n")
    );
}

/// Every one of `==`, `!=`, `<`, `<=`, `>`, `>=` matches upstream across the
/// full pairwise matrix — including the build-metadata cases where Python's
/// operators are mutually inconsistent.
#[test]
fn differential_comparison_matches_python() {
    let mut mismatches: Vec<String> = Vec::new();
    let mut checked = 0usize;

    for line in CORPUS.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.first() != Some(&"C") {
            continue;
        }
        let sa = unhex(cols[1]);
        let sb = unhex(cols[2]);
        let expected = cols[3];

        let a = Version::parse(&sa).expect("comparison corpus parses");
        let b = Version::parse(&sb).expect("comparison corpus parses");

        let actual: String = [a == b, a != b, a < b, a <= b, a > b, a >= b]
            .iter()
            .map(|x| if *x { '1' } else { '0' })
            .collect();

        checked += 1;
        if actual != expected {
            mismatches.push(format!(
                "{:?} vs {:?}: python(eq,ne,lt,le,gt,ge)={} rust={}",
                sa, sb, expected, actual
            ));
        }
    }

    assert!(checked > 0, "corpus contained no comparison rows");
    assert!(
        mismatches.is_empty(),
        "{} of {} comparison pairs diverged from Python:\n{}",
        mismatches.len(),
        checked,
        mismatches.join("\n")
    );
}
