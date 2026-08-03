//! Differential test against the original Python implementation.
//!
//! `tests/corpus.tsv` is produced by `tools/gen_corpus.py`, which executes
//! `source-original/semantic_version/base.py` and records what it actually does.
//! These tests assert the Rust port reproduces that recorded behavior, so the
//! oracle is upstream itself rather than anyone's reading of it.
//!
//! The generator also copies the upstream test suite's fixture lists verbatim
//! and verifies them against the upstream source by AST comparison, then emits
//! them as `U` rows. `corpus_covers_every_upstream_fixture` proves the corpus
//! actually exercises all of them.
//!
//! Regenerate with:
//!   python tools/gen_corpus.py ../source-original tests/corpus.tsv

use semantic_version::{Field, ParseError, TruncateLevel, Version};
use std::collections::{BTreeSet, HashSet};

const CORPUS: &str = include_str!("corpus.tsv");

/// Parse inputs where the Rust port is *known* to differ from Python, with the
/// exact divergence asserted. Documented as X2 and X3 in DECISIONS.md.
///
/// Each entry is (input, python_kind, rust_kind). An entry that stops diverging
/// fails the test, so this list cannot silently rot.
const KNOWN_DIVERGENCES: &[(&str, &str, &str)] = &[
    // X2: Python's `\d` and str.isdigit() accept non-ASCII digits.
    ("\u{661}.\u{662}.\u{663}", "OK", "Invalid"),
    // X3: Python ints are unbounded; major/minor/patch are u64 here.
    ("18446744073709551616.0.0", "OK", "NumericOverflow"),
    ("99999999999999999999999999.0.0", "OK", "NumericOverflow"),
];

/// Every fixture group the corpus is expected to carry, as
/// (upstream file, class, attribute). If `gen_corpus.py` ever stops emitting a
/// group, this set changes and the regression test fails rather than silently
/// losing coverage.
const EXPECTED_FIXTURE_GROUPS: &[(&str, &str, &str)] = &[
    ("test_base.py", "TopLevelTestCase", "versions"),
    ("test_base.py", "TopLevelTestCase", "valid_strings"),
    ("test_base.py", "TopLevelTestCase", "invalid_strings"),
    ("test_base.py", "VersionTestCase", "versions"),
    ("test_base.py", "VersionTestCase", "test_stable_ordering"),
    (
        "test_base.py",
        "VersionTestCase",
        "test_bump_clean_versions",
    ),
    (
        "test_base.py",
        "VersionTestCase",
        "test_bump_prerelease_versions",
    ),
    ("test_base.py", "VersionTestCase", "test_truncate"),
    ("test_parsing.py", "ParsingTestCase", "invalids"),
    ("test_parsing.py", "ParsingTestCase", "valids"),
    ("test_parsing.py", "ParsingTestCase", "valid_fields"),
    ("test_parsing.py", "ComparisonTestCase", "order"),
    ("test_parsing.py", "ComparisonTestCase", "unordered"),
];

/// Total number of `U` rows expected. Pinned so that adding or dropping an
/// upstream fixture forces a deliberate review instead of drifting silently.
const EXPECTED_FIXTURE_ROWS: usize = 90;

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

/// Decode a comma-separated hex list; the empty string means an empty list.
fn unhex_list(s: &str) -> Vec<String> {
    if s.is_empty() {
        Vec::new()
    } else {
        s.split(',').map(unhex).collect()
    }
}

fn rows(tag: &str) -> impl Iterator<Item = Vec<&str>> + '_ {
    CORPUS.lines().filter_map(move |line| {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.first() == Some(&tag) {
            Some(cols)
        } else {
            None
        }
    })
}

fn is_known_divergence(input: &str) -> bool {
    KNOWN_DIVERGENCES.iter().any(|(i, _, _)| *i == input)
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

    for cols in rows("P") {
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
                "known divergence for {:?} changed; update DECISIONS.md",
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

/// Field-level equivalence, mirroring `VersionTestCase.test_parsing`: not just
/// that the string round-trips, but that major/minor/patch and the prerelease
/// and build identifier lists are split exactly as upstream splits them.
#[test]
fn differential_fields_match_python() {
    let mut mismatches: Vec<String> = Vec::new();
    let mut checked = 0usize;

    for cols in rows("F") {
        let input = unhex(cols[1]);
        if is_known_divergence(&input) {
            continue;
        }

        let v = match Version::parse(&input) {
            Ok(v) => v,
            Err(e) => {
                mismatches.push(format!("{:?}: python parsed, rust failed: {}", input, e));
                continue;
            }
        };

        let expected = (
            cols[2].parse::<u64>().expect("major"),
            cols[3].parse::<u64>().expect("minor"),
            cols[4].parse::<u64>().expect("patch"),
            unhex_list(cols[5]),
            unhex_list(cols[6]),
        );
        let actual = (
            v.major,
            v.minor,
            v.patch,
            v.prerelease.clone(),
            v.build.clone(),
        );

        checked += 1;
        if actual != expected {
            mismatches.push(format!(
                "{:?}: python={:?} rust={:?}",
                input, expected, actual
            ));
        }
    }

    assert!(checked > 0, "corpus contained no field rows");
    assert!(
        mismatches.is_empty(),
        "{} of {} field breakdowns diverged from Python:\n{}",
        mismatches.len(),
        checked,
        mismatches.join("\n")
    );
}

/// `next_major`/`next_minor`/`next_patch` match upstream across every parseable
/// corpus input, mirroring `VersionTestCase.test_bump_clean_versions` and
/// `test_bump_prerelease_versions`.
///
/// Rows whose result would exceed `u64::MAX` are not emitted by the generator
/// (X3 propagating into `next_*`), so nothing here silently passes on a value
/// the port cannot represent.
#[test]
fn differential_next_matches_python() {
    let mut mismatches: Vec<String> = Vec::new();
    let mut checked = 0usize;

    for cols in rows("N") {
        let input = unhex(cols[1]);
        if is_known_divergence(&input) {
            continue;
        }
        let v = Version::parse(&input).expect("N rows are parseable");

        let expected = [unhex(cols[2]), unhex(cols[3]), unhex(cols[4])];
        let actual = [
            v.next_major().to_string(),
            v.next_minor().to_string(),
            v.next_patch().to_string(),
        ];

        checked += 1;
        for (i, name) in ["next_major", "next_minor", "next_patch"]
            .iter()
            .enumerate()
        {
            if actual[i] != expected[i] {
                mismatches.push(format!(
                    "{:?}.{}(): python={:?} rust={:?}",
                    input, name, expected[i], actual[i]
                ));
            }
        }
    }

    assert!(checked > 0, "corpus contained no next_* rows");
    assert!(
        mismatches.is_empty(),
        "{} bump results diverged from Python across {} versions:\n{}",
        mismatches.len(),
        checked,
        mismatches.join("\n")
    );
}

/// `truncate` matches upstream at every level, mirroring
/// `VersionTestCase.test_truncate`. Column order matches `TRUNCATE_LEVELS` in
/// the generator: build, prerelease, patch, minor, major.
#[test]
fn differential_truncate_matches_python() {
    let levels = [
        TruncateLevel::Build,
        TruncateLevel::Prerelease,
        TruncateLevel::Patch,
        TruncateLevel::Minor,
        TruncateLevel::Major,
    ];
    let names = ["build", "prerelease", "patch", "minor", "major"];

    let mut mismatches: Vec<String> = Vec::new();
    let mut checked = 0usize;

    for cols in rows("T") {
        let input = unhex(cols[1]);
        if is_known_divergence(&input) {
            continue;
        }
        let v = Version::parse(&input).expect("T rows are parseable");

        checked += 1;
        for (i, level) in levels.iter().enumerate() {
            let expected = unhex(cols[2 + i]);
            let actual = v.truncate(*level).to_string();
            if actual != expected {
                mismatches.push(format!(
                    "{:?}.truncate({:?}): python={:?} rust={:?}",
                    input, names[i], expected, actual
                ));
            }
        }
    }

    assert!(checked > 0, "corpus contained no truncate rows");
    assert!(
        mismatches.is_empty(),
        "{} truncate results diverged from Python across {} versions:\n{}",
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

    for cols in rows("C") {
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

/// Regression test: the corpus carries every fixture from the upstream test
/// suite, and exercises each one.
///
/// `gen_corpus.py` verifies its verbatim fixture copies against the upstream
/// source by AST comparison before generating (failing generation outright on
/// any drift). This test guards the other half — that the copies actually reach
/// the corpus and get exercised, rather than being copied and then dropped.
#[test]
fn corpus_covers_every_upstream_fixture() {
    let mut groups: BTreeSet<(String, String, String)> = BTreeSet::new();
    let mut fixtures: Vec<String> = Vec::new();

    for cols in rows("U") {
        groups.insert((unhex(cols[1]), unhex(cols[2]), unhex(cols[3])));
        fixtures.push(unhex(cols[4]));
    }

    // 1. Every expected fixture group is present, and no unexpected ones.
    let expected: BTreeSet<(String, String, String)> = EXPECTED_FIXTURE_GROUPS
        .iter()
        .map(|(f, c, a)| (f.to_string(), c.to_string(), a.to_string()))
        .collect();
    assert_eq!(
        groups, expected,
        "upstream fixture groups in the corpus do not match the expected set"
    );

    // 2. The fixture count is pinned, so adding or dropping one forces review.
    assert_eq!(
        fixtures.len(),
        EXPECTED_FIXTURE_ROWS,
        "upstream fixture count changed; re-verify against the original suite"
    );

    // 3. Every fixture is actually exercised by a parse row.
    let parsed_inputs: HashSet<String> = rows("P").map(|c| unhex(c[1])).collect();
    let missing: Vec<&String> = fixtures
        .iter()
        .filter(|f| !parsed_inputs.contains(*f))
        .collect();
    assert!(
        missing.is_empty(),
        "upstream fixtures absent from the parse corpus: {:?}",
        missing
    );

    // 4. Every fixture that parses is also in the pairwise comparison matrix.
    let compared: HashSet<String> = rows("C").map(|c| unhex(c[1])).collect();
    let missing_cmp: Vec<&String> = fixtures
        .iter()
        .filter(|f| Version::parse(f).is_ok() && !compared.contains(*f))
        .collect();
    assert!(
        missing_cmp.is_empty(),
        "parseable upstream fixtures absent from the comparison matrix: {:?}",
        missing_cmp
    );
}

/// The `ComparisonTestCase.unordered` groups are the fixtures that pin Python's
/// inconsistent operator behavior on build metadata. Asserted directly, in the
/// same shape as upstream's `test_unordered`, so the intent survives even if
/// the corpus is regenerated differently.
// Upstream asserts each operator's result individually rather than deriving one
// from another, which is the whole point on a type whose operators are mutually
// inconsistent. The negated form is the faithful translation.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
#[test]
fn upstream_test_unordered_semantics() {
    let groups: [&[&str]; 3] = [
        &["1.0.0-rc.1", "1.0.0-rc.1+build.1"],
        &["1.0.0", "1.0.0+0.3.7"],
        &[
            "1.3.7",
            "1.3.7+build",
            "1.3.7+build.2.b8f12d7",
            "1.3.7+build.11.e0f985a",
        ],
    ];

    for group in groups {
        for (i, a) in group.iter().enumerate() {
            for b in group.iter().skip(i + 1) {
                let v1 = Version::parse(a).expect("upstream fixture parses");
                let v2 = Version::parse(b).expect("upstream fixture parses");

                // Mirrors tests/test_parsing.py::ComparisonTestCase::test_unordered.
                assert_eq!(v1, v1, "{:?} != itself", a);
                assert!(!(v1 == v2), "{:?} == {:?} but build differs", a, b);
                assert!(v1 != v2, "{:?} !!= {:?}", a, b);
                assert!(!(v1 < v2), "{:?} !< {:?}", a, b);
                assert!(v1 <= v2, "{:?} !<= {:?}", a, b);
                assert!(!(v2 > v1), "{:?} !> {:?}", b, a);
                assert!(v2 >= v1, "{:?} !>= {:?}", b, a);
            }
        }
    }
}
