# Final report — Rust port of `python-semanticversion`

Release audit for Phase 1 (core `Version` type).
Upstream reference: `rbarrois/python-semanticversion` @ `2cbbee3`.

---

## 1. Completed work

A zero-dependency Rust crate implementing the core `Version` type:

| deliverable | file |
| --- | --- |
| `Version` struct, `ParseError`, `FromStr`, `Display`, comparison | `src/version.rs` |
| Crate root and re-exports | `src/lib.rs` |
| Differential tests against recorded Python behavior | `tests/differential.rs` |
| Recorded upstream behavior, 3903 cases | `tests/corpus.tsv` |
| Corpus generator and upstream fixture verifier | `tools/gen_corpus.py` |
| Decisions, divergences, rationale | `DECISIONS.md` |
| Build/test/usage instructions | `README.md` |
| Chronological log | `CHANGELOG.md` |
| BSD-2-Clause with upstream notice retained | `LICENSE` |

**Scope delivered:** parsing (`Version.parse`, `partial=False`), `Display`
round-trip, and full SemVer 2.0.0 §11 precedence, matching Python's operator
semantics exactly.

**Scope explicitly not delivered** (out of Phase 1): `SimpleSpec`, `NpmSpec`,
`Range`, `SpecItem`, `coerce()`, `partial=True`, the kwargs constructor, and any
Python bridge.

### Verification approach

The distinguishing feature of this port is that correctness is established by
**executing the original implementation**, not by reading it.
`tools/gen_corpus.py` loads `base.py` directly by path, runs every candidate
input through it, and records the observed result. `tests/differential.rs`
asserts the Rust port reproduces that recording.

This is what caught D7 (trailing-newline acceptance), a divergence that a
careful reading of the regex did not reveal.

---

## 2. Test results

All figures from a **fresh clone of the committed state**, built in a clean
target directory.

| gate | command | result |
| --- | --- | --- |
| Build | `cargo build` | pass |
| Format | `cargo fmt --check` | pass |
| Lint | `cargo clippy --all-targets -- -D warnings` | pass |
| Tests | `cargo test` | **25 passed, 0 failed** |

### Test breakdown

| suite | count | covers |
| --- | --- | --- |
| Unit (`src/version.rs`) | 20 | parsing, error ordering, `Display` round-trip, SemVer §11 precedence with semver.org examples |
| Differential (`tests/differential.rs`) | 5 | equivalence with recorded Python behavior |

### Corpus coverage

| category | rows | asserted | failed |
| --- | --- | --- | --- |
| Upstream fixtures (`U`) | 79 | 79 | 0 |
| Parse outcomes (`P`) | 143 | 140 compared + 3 asserted as known divergences | 0 |
| Field breakdowns (`F`) | 81 | 78 compared + 3 skipped (known divergence) | 0 |
| Comparison pairs (`C`) | 3600 | 3600 | 0 |
| **Total** | **3903** | **3903** | **0** |

The 3600 comparison pairs assert all six operators (`==`, `!=`, `<`, `<=`, `>`,
`>=`) against upstream — 21600 individual operator comparisons, all matching.

### Reproducibility

Regenerating the corpus from upstream produces a **byte-identical** file to the
committed one, and the fixture verifier confirms all 10 upstream fixture groups
are unchanged.

---

## 3. Known divergences

Two, both deliberate. Both are asserted in
`tests/differential.rs::KNOWN_DIVERGENCES` with their exact expected behavior,
so if either ever *stops* diverging the test fails rather than drifting.

| id | divergence | rationale |
| --- | --- | --- |
| **X2** | Non-ASCII digits rejected. Python accepts `١.٢.٣` as `1.2.3` via `\d` / `str.isdigit()`. | The SemVer 2.0.0 grammar is ASCII. Matching Python means abandoning the spec to chase a `re` quirk. |
| **X3** | `major`/`minor`/`patch` are `u64`; Python's ints are unbounded. `18446744073709551616.0.0` parses upstream, errors here. | Phase 1 specifies `u64` field types. Affects only the three core components — prerelease/build identifiers are compared without integer parsing (D5) and remain unbounded. |

**Neither is reachable by the original test suite.** All 10 `.py` files under
`source-original/tests/` were scanned four ways — raw non-ASCII bytes, unicode
escape sequences (`\u`/`\U`/`\N{`/`\x`/`chr(`/`unicodedata`, which would produce
non-ASCII digits at runtime from pure-ASCII source), every integer literal, and
every string literal AST-evaluated then scanned for `Nd`-category characters and
oversized digit runs. **Zero hits.** The largest numeric value anywhere in the
suite is `9999`, leaving ~1.8e15 of headroom against `u64::MAX`.

---

## 4. Engineering decisions

Full rationale in [DECISIONS.md](DECISIONS.md). Summary:

| id | decision |
| --- | --- |
| D1 | Hand-rolled parser instead of a `regex` dependency — sound because section separators cannot appear in any section to their left, so no backtracking is possible. Keeps the crate at zero dependencies. |
| D2 | Upstream's four-pass validation *order* is preserved, so multi-defect inputs report the same error Python reports first. Enforced by comparing error kind, not just accept/reject. |
| D3 | `1.2.3-` and `1.2.3+` are malformed, not empty sections. |
| D4 | `0alpha` is a legal prerelease identifier; `01` is not. |
| D5 | Numeric identifiers compared by digit-count-then-lexicographic, not `u64` parsing, so arbitrarily long ones work as in Python. |
| **D6** | **`PartialEq` is build-sensitive, `PartialOrd` is not, and `Ord` is deliberately unimplemented** — reproducing Python's mutually inconsistent operators. The most consequential decision in the port. |
| D7 | One trailing newline is accepted, because Python's `$` matches before it. Found by the differential harness. |
| D8 | Upstream fixtures imported verbatim and proved identical by AST comparison; both verifiers negative-tested. |

### On D6

Upstream's operators are not internally consistent: for `1.0.0+a` vs `1.0.0+b`,
`__eq__` is False while `__le__` and `__ge__` are both True. Rust's `Ord`
contract cannot represent that, so implementing `Ord` would have forced a
divergence from Python in one direction or another.

The port therefore derives `PartialEq`/`Eq`/`Hash` (build-sensitive, matching
`__eq__`/`__hash__`), implements `PartialOrd` ignoring build (matching `__lt__`
and friends), and does not implement `Ord`.

This knowingly violates `PartialOrd`'s documented consistency rule, because
Python violates it. It is a logic contract, not a safety one — nothing in the
crate is `unsafe`. The cost is that `.sort()`, `.max()`, and `BTreeMap` are
unavailable; `Version::precedence_cmp` and `Version::cmp_with_build` are
provided for use with `sort_by`, mirroring Python's `precedence_key`.

Two independent confirmations this is right: all 3600 comparison pairs match
upstream, and upstream's own `tests/test_parsing.py::test_unordered` asserts
exactly this matrix — a design where `Eq` ignored build would fail it.

---

## 5. Remaining limitations

| limitation | impact | status |
| --- | --- | --- |
| X2 — non-ASCII digits rejected | none on the original test suite | accepted, documented, asserted |
| X3 — `u64` bounds on core components | none on the original test suite | accepted, documented, asserted |
| No `Ord` | `.sort()` / `BTreeMap` unavailable; use `sort_by` with the provided comparators | deliberate, see D6 |
| Phase 2 not started | `Spec`/`Range`/`coerce`/`partial` unimplemented | out of scope by design |
| Commit history groups by concern | D6 and D7 land in one commit rather than as separate behavioral changes | cosmetic; files already existed in final form when the repo was initialised |
| `LICENSE` carries only upstream's copyright line | the port author may wish to add their own attribution line | one-line change if desired |

### Environment note

`cargo` cannot create `target/` inside the project directory in the sandbox used
for development, so builds there run with `CARGO_TARGET_DIR` set to a scratch
path. This affects only how the build is invoked in that environment — an
ordinary `cargo test` works normally, as confirmed by the clean-checkout runs.

---

## 6. Submission checklist

| # | item | status | evidence |
| --- | --- | --- | --- |
| 1 | Builds from a clean checkout | PASS | fresh `git clone` + clean target dir, `cargo build` exit 0 |
| 2 | `cargo fmt` passes | PASS | `cargo fmt --check` exit 0 on clean checkout |
| 3 | `cargo clippy --all-targets -D warnings` passes | PASS | exit 0 on clean checkout |
| 4 | `cargo test` passes | PASS | 25 passed, 0 failed |
| 5 | All known divergences documented | PASS | X2, X3 in `DECISIONS.md`, asserted in `KNOWN_DIVERGENCES` |
| 6 | `DECISIONS.md` complete | PASS | D1–D8, X1–X3, exclusions, upstream confirmation |
| 7 | `README.md` has build and run instructions | PASS | build, test, lint, regenerate, usage; examples compile-verified |
| 8 | LICENSE attribution correct | PASS | BSD-2-Clause with upstream notice retained per clause 1; derivative status stated |
| 9 | No accidental debug code | PASS | no `dbg!`/`println!`/`eprintln!`/`todo!`/`unimplemented!`; two `panic!` calls are `#[cfg(test)]` assertion helpers |
| 10 | No undocumented TODO/FIXME | PASS | zero `TODO`/`FIXME`/`XXX`/`HACK` in the tree |
| 11 | Original test suite unchanged | PASS | `git status --porcelain` empty in `source-original`; no diff to `tests/` or `semantic_version/` |
| 12 | `FINAL_REPORT.md` generated | PASS | this document |

### Note on item 11

No import redirection was necessary. `tools/gen_corpus.py` loads
`semantic_version/base.py` directly by path via `importlib`, deliberately
bypassing the package `__init__.py` (which requires installed distribution
metadata). The original repository is byte-for-byte unmodified.

### Fixes applied during this audit

Only issues affecting correctness or submission quality; no working code was
refactored.

1. **Added `LICENSE`** — `Cargo.toml` declared `license = "BSD-2-Clause"` but no
   notice was shipped. Clause 1 requires retaining it in a derivative work.
2. **Added `README.md`** and **`DECISIONS.md`** — both were missing.
3. **Restructured `CHANGELOG.md`** — decision rationale moved into
   `DECISIONS.md` as the single authoritative source, eliminating duplicated
   content that could drift.
4. **Corrected a stale figure** — D6 cited 1681 comparison pairs from before the
   corpus grew; the current figure is 3600.
