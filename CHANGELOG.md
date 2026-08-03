# CHANGELOG

Chronological log for the Rust port of `rbarrois/python-semanticversion`.

Rationale for each decision lives in [DECISIONS.md](DECISIONS.md), which is
authoritative; entries here refer to it by ID (D1–D9, X1–X3). Bridge decisions
(B1–B6) are tabulated in [EQUIVALENCE_REPORT.md](EQUIVALENCE_REPORT.md).

---

## Phase 1 — core `Version` type

### Verification status: VERIFIED

Toolchain installed during this work (rustup, `x86_64-pc-windows-gnu` host —
MSVC was absent, and the GNU host bundles its own linker).

| check | result |
| --- | --- |
| `cargo build` (clean checkout) | clean |
| `cargo fmt --check` | clean |
| `cargo clippy --all-targets -- -D warnings` | clean |
| `cargo test` | 30 passed, 0 failed |
| `cargo run --example demo` | exit 0 |
| upstream Python tests via bridge | 14 run, 14 passed, 8 reported unsupported |

Behavior is checked against upstream by **execution**, not by reading.
`tools/gen_corpus.py` loads `base.py` directly and records what it actually does
across 5558 corpus rows — 90 upstream fixtures, 154 parse inputs, 92 field
breakdowns, 89 bump results, 92 truncation results, and all 5041 ordered pairs
of 71 versions. `tests/differential.rs` asserts the port reproduces it.

Regenerate (not needed to build or test; the corpus is committed):

    python tools/gen_corpus.py ../source-original tests/corpus.tsv

### Entries

**Core `Version` type** — parsing, `Display`, and SemVer 2.0.0 §11 precedence.
Hand-rolled parser, zero dependencies (D1). Upstream's four-pass validation
order preserved so multi-defect inputs report the same error Python reports
(D2, D3, D4). Numeric identifiers compared without `u64` parsing, so
arbitrarily long ones keep working (D5).

**Comparison model reworked for Python exactness** (D6). Replaced an initial
design in which `Eq`/`Ord` ignored build metadata. `PartialEq`/`Eq`/`Hash` are
now derived (build-sensitive, matching `__eq__`/`__hash__`); `PartialOrd`
ignores build (matching `__lt__` and friends); `Ord` is deliberately not
implemented. Confirmed by upstream's own `test_unordered`, which the earlier
design would have failed.

**Trailing-newline acceptance** (D7). Found by the differential harness, not by
reading the source: Python's `$` matches before a single trailing newline, so
`"1.2.3\n"` parses upstream. Boundary probed against `base.py` and pinned by six
negative cases.

**Differential harness added.** Executes the original implementation and records
its behavior as the test oracle. This is what surfaced D7.

**Upstream fixtures imported verbatim and verified** (D8). All 10 Phase 1
fixture groups copied literally, then proved identical to the originals by AST
comparison. Both verifiers negative-tested. Added `F` rows for field-level
equivalence, and two regression tests pinning fixture coverage. Corpus grew
1796 → 3903 rows.

**Upstream test suite scanned for X2/X3 coverage.** Zero hits across all 10
files, checked four ways. Both divergences accepted as permanent.

**Release audit.** Added `LICENSE` (BSD-2-Clause, upstream notice retained as
required for a derivative work), `README.md`, `DECISIONS.md`, and
`FINAL_REPORT.md`. Verified clean-checkout build, README examples compile, and
upstream repository is unmodified.

**`next_major`/`next_minor`/`next_patch` and `truncate`** (D9). Closed the
largest remaining Version-scoped behavioral gap. Added `N` and `T` corpus rows
recording upstream's results, and imported the three inline fixture groups.
Corpus 3903 → 5558 rows; tests 25 → 30.

**Runnable demo added.** `cargo run --example demo` — a seven-part tour whose
every printed value is covered by the differential suite.

**PyO3 bridge added.** Executes the original, unmodified upstream test suite
against the Rust implementation for the first time: 14 run, 14 passed, 8
reported as unsupported rather than made to pass. The bridge is a separate crate
containing no version logic; `git diff HEAD -- src/ Cargo.toml` is empty. See
[BRIDGE.md](BRIDGE.md).

**`EQUIVALENCE_REPORT.md` added.** Consolidated equivalence evidence: API
mapping derived by introspecting both implementations, comparison and parser
rules with spec citations, error behavior, corpus statistics, coverage,
divergences, and rationale for all 15 decisions.

**Documentation audit.** Refreshed stale figures across `CHANGELOG`,
`FINAL_REPORT`, and `README`; reordered `DECISIONS` so D8 precedes D9; corrected
two code comments that pointed at `CHANGELOG.md` for X2/X3 after those moved to
`DECISIONS.md`; added benchmark and release-build instructions.

### Resolved blockers

- Git repository — `rust-port/` is now version-controlled in small logical commits.
- Upstream fixtures — imported verbatim and verified (D8).
- `tests/corpus.tsv` line endings — **empirically disproven as a risk.** A clone
  with `core.autocrlf=true` produces a CRLF working copy, and the full suite
  passes on it. `str::lines()` splits on both `\n` and `\r\n`, and all corpus
  payloads are hex-encoded. No `.gitattributes` needed.

### Standing limitation

`cargo` cannot create `target/` inside the project directory in this sandbox, so
builds here run with `CARGO_TARGET_DIR` pointed at a scratch path. This affects
only how the build is invoked in this environment — a normal `cargo test` works
on an ordinary machine, as confirmed by the clean-checkout run.
