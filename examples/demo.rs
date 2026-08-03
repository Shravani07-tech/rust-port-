//! Runnable tour of the port.
//!
//!     cargo run --example demo
//!
//! Every behavior shown here is asserted against the original Python
//! implementation by the differential suite; the values printed are the values
//! `semantic_version` produces.

use semantic_version::{TruncateLevel, Version};

fn rule(title: &str) {
    println!("\n\x1b[1m{}\x1b[0m", title);
    println!("{}", "-".repeat(title.len()));
}

fn main() {
    println!("semantic-version — Rust port of rbarrois/python-semanticversion");
    println!("Phase 1: core Version type");

    // ---------------------------------------------------------------- parsing
    rule("1. Parsing");

    let v = Version::parse("1.1.3-rc42.3-14-15.24+build.2012-04-13.223").unwrap();
    println!("input      1.1.3-rc42.3-14-15.24+build.2012-04-13.223");
    println!("major      {}", v.major);
    println!("minor      {}", v.minor);
    println!("patch      {}", v.patch);
    println!("prerelease {:?}", v.prerelease);
    println!("build      {:?}", v.build);
    println!("round-trip {}", v);
    assert_eq!(v.to_string(), "1.1.3-rc42.3-14-15.24+build.2012-04-13.223");

    // ------------------------------------------------------ rejection reasons
    rule("2. Rejection reasons match Python's, including which error comes first");

    for bad in [
        "1.2",            // wrong shape
        "01.2.3",         // leading zero in major
        "1.2.3-alpha.01", // leading zero in a numeric prerelease identifier
        "1.2.3-alpha..1", // empty identifier
        "1.2.3-",         // empty section: the regex requires 1+ chars
        "01.2.3-a..b",    // two defects: upstream reports the leading zero
    ] {
        println!(
            "{:<18} -> {}",
            format!("{:?}", bad),
            Version::parse(bad).unwrap_err()
        );
    }

    // A quirk found by differential testing, not by reading the source:
    // Python's `$` matches before a single trailing newline, so this parses.
    println!();
    println!(
        "{:<18} -> ok, prints as {}",
        "\"1.2.3\\n\"",
        Version::parse("1.2.3\n").unwrap()
    );
    println!(
        "{:<18} -> {}",
        "\"1.2.3\\n\\n\"",
        Version::parse("1.2.3\n\n").unwrap_err()
    );

    // ------------------------------------------------------------- precedence
    rule("3. SemVer 2.0.0 section 11 precedence");

    let chain = [
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-alpha.beta",
        "1.0.0-beta",
        "1.0.0-beta.2",
        "1.0.0-beta.11",
        "1.0.0-rc.1",
        "1.0.0",
    ];
    println!("{}", chain.join(" < "));
    for pair in chain.windows(2) {
        assert!(Version::parse(pair[0]).unwrap() < Version::parse(pair[1]).unwrap());
    }
    println!("(verified: beta.11 > beta.2 numerically, and alpha.1 < alpha.beta");
    println!(" because numeric identifiers rank below alphanumeric ones)");

    // ------------------------------------------- the build-metadata edge case
    rule("4. Build metadata: Python's operators are mutually inconsistent");

    let a = Version::parse("1.0.0+a").unwrap();
    let b = Version::parse("1.0.0+b").unwrap();
    println!("a = 1.0.0+a,  b = 1.0.0+b");
    println!("a == b   {:<6}  (__eq__ compares build)", a == b);
    println!("a != b   {:<6}", a != b);
    println!("a <  b   {:<6}  (__lt__ ignores build)", a < b);
    println!("a >  b   {:<6}", a > b);
    println!(
        "a <= b   {:<6}  <- True even though a == b is False",
        a <= b
    );
    println!("a >= b   {:<6}", a >= b);
    println!();
    println!("This is why `Ord` is deliberately not implemented: no total order");
    println!("can produce that matrix. See DECISIONS.md D6.");

    // ---------------------------------------------------------------- sorting
    rule("5. Sorting without Ord");

    let mut versions: Vec<Version> = [
        "1.0.0",
        "1.0.0-rc.1",
        "0.9.9",
        "1.0.0-alpha.1",
        "1.0.1",
        "1.0.0-alpha",
    ]
    .iter()
    .map(|s| Version::parse(s).unwrap())
    .collect();

    versions.sort_by(Version::precedence_cmp); // matches Python's sorted()
    let sorted: Vec<String> = versions.iter().map(|v| v.to_string()).collect();
    println!("sort_by(Version::precedence_cmp)");
    println!("  {}", sorted.join("  ->  "));

    // ------------------------------------------------------- bumping/truncate
    rule("6. Bumping and truncation");

    println!(
        "{:<18} {:<12} {:<12} next_patch",
        "version", "next_major", "next_minor"
    );
    for text in [
        "1.0.0+build",
        "1.1.0+build",
        "1.0.1+build",
        "1.0.0-pre+build",
    ] {
        let v = Version::parse(text).unwrap();
        println!(
            "{:<18} {:<12} {:<12} {}",
            text,
            v.next_major().to_string(),
            v.next_minor().to_string(),
            v.next_patch()
        );
    }
    println!();
    println!("Note 1.0.0-pre.next_major() is 1.0.0, not 2.0.0 — a prerelease of an");
    println!("already-clean component bumps *to* it rather than past it.");

    println!();
    let t = Version::parse("3.2.1-pre+build").unwrap();
    println!("3.2.1-pre+build truncated:");
    for (level, name) in [
        (TruncateLevel::Build, "build"),
        (TruncateLevel::Prerelease, "prerelease"),
        (TruncateLevel::Patch, "patch (default)"),
        (TruncateLevel::Minor, "minor"),
        (TruncateLevel::Major, "major"),
    ] {
        println!("  {:<16} {}", name, t.truncate(level));
    }

    // ----------------------------------------------------------- divergences
    rule("7. Known divergences from Python (both deliberate, both documented)");

    println!("X2  non-ASCII digits rejected; Python accepts them via \\d");
    println!(
        "    Version::parse(\"\\u{{661}}.\\u{{662}}.\\u{{663}}\") -> {}",
        Version::parse("\u{661}.\u{662}.\u{663}").unwrap_err()
    );
    println!();
    println!("X3  major/minor/patch are u64; Python's ints are unbounded");
    println!(
        "    Version::parse(\"18446744073709551616.0.0\") -> {}",
        Version::parse("18446744073709551616.0.0").unwrap_err()
    );
    println!();
    println!("Neither is reachable by the original Python test suite (verified");
    println!("by scanning all 10 test files four ways). Both are asserted as");
    println!("divergences, so they fail the suite if they ever stop diverging.");

    rule("Validation");
    println!("30 Rust tests   : 23 unit + 7 differential");
    println!("5558 corpus cases recorded by executing the original base.py");
    println!("14 upstream Python tests run against this code via the PyO3 bridge");
    println!("                  (14 passed; 8 more reported as unsupported)");
    println!();
    println!("  cargo test                      # Rust suite");
    println!("  .\\bridge\\build_and_test.ps1     # original Python tests");
    println!("  cargo run --release --example bench");
    println!("  python tools/gen_corpus.py ../source-original tests/corpus.tsv");
}
