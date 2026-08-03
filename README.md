# semantic-version

A Rust port of [python-semanticversion](https://github.com/rbarrois/python-semanticversion)
(`rbarrois/python-semanticversion`).

**Phase 1 scope: the core `Version` type only** — parsing, display, and SemVer
2.0.0 precedence. No spec/range matching (`SimpleSpec`, `NpmSpec`, `Range`), no
`coerce()`, no `partial=True` support, no Python bridge.

The goal is **behavioral equivalence with the Python original**, not idiomatic
Rust. Where the two conflict, Python wins and the deviation is recorded in
[DECISIONS.md](DECISIONS.md). Read that file before changing comparison or
parsing behavior — several choices here are deliberate and counter-idiomatic.

## Requirements

| | |
| --- | --- |
| Rust | stable toolchain (developed and tested on 1.97.1) |
| Dependencies | **none** — the crate has zero third-party dependencies |
| Python 3 | *only* to regenerate the differential corpus; not needed to build or test |

## Upstream Python tests

A minimal PyO3 bridge runs the **original, unmodified** upstream test suite
against this Rust implementation:

```powershell
.\bridge\build_and_test.ps1
```

```
supported   : 14 run, 14 passed, 0 failed, 0 errored
unsupported : 8 reported, not implemented
```

The bridge is a separate crate containing no version logic; the core is
untouched. See [BRIDGE.md](BRIDGE.md).

## Demo

```sh
cargo run --example demo
```

A runnable tour: parsing, upstream-matching error messages, SemVer §11
precedence, the build-metadata operator matrix that explains why `Ord` is
absent, sorting, bumping/truncation, and both known divergences.

## Build

```sh
cargo build              # debug
cargo build --release    # optimised
```

Debug builds keep integer overflow checks on, which is what you want while
developing: `next_major()` on a `u64::MAX` major panics loudly instead of
wrapping silently (see [DECISIONS.md](DECISIONS.md) D9 / X3).

## Benchmark

```sh
cargo run --release --example bench
```

A dependency-free micro-benchmark over parsing, `Display`, comparison, and
bumping. **Build with `--release`** — measured across repeated runs, a debug
build is **3–12× slower** depending on the operation (cheap comparisons suffer
most; parsing least).

It is a rough timing harness, not a rigorous benchmark: single-threaded,
wall-clock, and no statistical treatment beyond a median. On the development
machine — a 2-core mobile CPU on a balanced power plan — repeated runs of the
*same* binary varied by up to ~300% on the cheapest operations. Treat the
output as indicative only, and compare like-for-like on one machine rather than
quoting absolute figures.

## Test

```sh
cargo test
```

This runs two suites:

- **23 unit tests** in `src/version.rs` — parsing, display round-trip, SemVer
  2.0.0 §11 precedence with examples taken from semver.org, and
  bumping/truncation.
- **7 differential tests** in `tests/differential.rs` — assert the port against
  behavior *recorded from the actual Python implementation*, covering 5558
  corpus cases.

## Lint and format

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

Both are clean. Two `#[allow(clippy::neg_cmp_op_on_partial_ord)]` attributes
exist in tests, each with a comment explaining why the negated form is the
correct assertion there; see [DECISIONS.md](DECISIONS.md) D6.

## Regenerating the differential corpus

`tests/corpus.tsv` is committed, so this is **not** required to build or test.
Regenerate only when the upstream reference changes:

```sh
python tools/gen_corpus.py ../source-original tests/corpus.tsv
```

The path argument is a checkout of the original Python repository. The generator
loads `semantic_version/base.py` directly by path (never importing the package,
which requires installed distribution metadata) and **never modifies it**.

Before generating, it verifies that every upstream test fixture copied into
`gen_corpus.py` is still byte-identical to the original source, by AST
comparison. On any drift it aborts with exit code 2 rather than emitting a
corpus that silently disagrees with upstream.

## Usage

```rust
use semantic_version::Version;

// Parse via FromStr or the named alias.
let v: Version = "1.0.0-alpha.1+build.7".parse().unwrap();
assert_eq!(v.major, 1);
assert_eq!(v.prerelease, vec!["alpha".to_string(), "1".to_string()]);
assert_eq!(v.to_string(), "1.0.0-alpha.1+build.7");

// Precedence: a prerelease sorts below its release (SemVer 2.0.0 section 11.3).
assert!(Version::parse("1.0.0-alpha").unwrap() < Version::parse("1.0.0").unwrap());
```

### Sorting — read this

`Version` implements `PartialOrd` but **deliberately does not implement `Ord`**,
because Python's own comparison operators are mutually inconsistent on build
metadata (`==` is False while `<=` and `>=` are both True). Reproducing that
faithfully is incompatible with the `Ord` contract. See
[DECISIONS.md](DECISIONS.md) D6 for the full rationale.

Consequence: `.sort()`, `.max()`, and `BTreeMap` are unavailable. Use an
explicit comparator, exactly as Python requires an explicit `precedence_key`:

```rust
use semantic_version::Version;

let mut versions: Vec<Version> = ["1.0.0", "1.0.0-rc.1", "0.9.9"]
    .iter()
    .map(|s| Version::parse(s).unwrap())
    .collect();

// Matches Python's sorted(), which calls __lt__ and ignores build metadata.
versions.sort_by(Version::precedence_cmp);

// Matches Python's `precedence_key` property, which breaks ties on build.
versions.sort_by(Version::cmp_with_build);
```

## Layout

```
src/lib.rs              crate root, re-exports
src/version.rs          Version, ParseError, TruncateLevel, and all unit tests
examples/demo.rs        runnable tour (cargo run --example demo)
examples/bench.rs       micro-benchmark (cargo run --release --example bench)
bridge/                 PyO3 bridge + upstream Python test runner
tests/differential.rs   differential tests against recorded Python behavior
tests/corpus.tsv        5558 recorded cases (generated; committed)
tools/gen_corpus.py     corpus generator + upstream fixture verifier
DEMO_PACKAGE.md         demo script, judge Q&A, architecture, roadmap
EQUIVALENCE_REPORT.md   full API/rule/corpus/test equivalence evidence
DECISIONS.md            engineering decisions and known divergences
BRIDGE.md               PyO3 bridge and upstream Python test results
CHANGELOG.md            chronological log
FINAL_REPORT.md         release audit
```

## Known divergences from Python

Two, both deliberate, both asserted as divergences in the test suite so they
cannot drift silently:

| id | behavior |
| --- | --- |
| X2 | Non-ASCII digits (e.g. `١.٢.٣`) are rejected; Python accepts them via `\d`/`str.isdigit()`. |
| X3 | `major`/`minor`/`patch` are `u64`; Python's ints are unbounded. |

Neither is reachable by the original test suite. Details and rationale in
[DECISIONS.md](DECISIONS.md).

## License

Two-clause BSD, the same license as the original project, whose copyright notice
is retained in [LICENSE](LICENSE). This is a derivative work: parsing rules,
comparison semantics, and test fixtures are derived from
`rbarrois/python-semanticversion`.
