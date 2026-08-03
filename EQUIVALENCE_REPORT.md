# Equivalence report

Evidence that this Rust port reproduces `rbarrois/python-semanticversion`
(upstream @ `2cbbee3`) for the Phase 1 `Version` surface.

Every table below is derived from the source or from an executed run, not from
recollection. Where a claim is checkable, the check is named.

| summary | |
| --- | --- |
| Rust tests | **30** (23 unit + 7 differential), 0 failing |
| Differential corpus | **5558** recorded cases, 0 mismatches |
| Operator evaluations vs Python | **30,246**, 0 mismatches |
| Original Python tests executed | **14 run, 14 passed** (of 22 Version-scoped) |
| Upstream fixture groups verified byte-identical | **13** |
| Known divergences | **2**, both asserted as divergences |

Reproduce:

```sh
cargo test                                                    # 30 Rust tests
python tools/gen_corpus.py ../source-original tests/corpus.tsv # regenerate corpus
.\bridge\build_and_test.ps1                                    # upstream Python tests
```

---

## 1. API mapping

Upstream's `Version` surface enumerated by `inspect.getmembers`; instance
attributes compared on a live instance of each implementation.

### 1.1 Instance attributes

Verified by constructing `Version("1.2.3-a.1+b.2")` in **both** implementations
and comparing value *and* type.

| Python | type | Rust core | Bridge | Verified equal | Status |
| --- | --- | --- | --- | --- | --- |
| `major` | `int` | `major: u64` | `int` | yes | ✅ |
| `minor` | `int` | `minor: u64` | `int` | yes | ✅ |
| `patch` | `int` | `patch: u64` | `int` | yes | ✅ |
| `prerelease` | `tuple` | `Vec<String>` | `tuple` | yes | ✅ |
| `build` | `tuple` | `Vec<String>` | `tuple` | yes | ✅ |
| `partial` | `bool` | — | **absent** | — | ❌ not implemented |

`prerelease`/`build` are exposed as **tuples**, not lists.
`VersionTestCase.test_parsing` compares against tuple literals, so a list would
fail despite identical contents.

### 1.2 Methods and properties

| Python | Rust core | Bridge | Status |
| --- | --- | --- | --- |
| `next_major()` | `Version::next_major` | `next_major()` | ✅ |
| `next_minor()` | `Version::next_minor` | `next_minor()` | ✅ |
| `next_patch()` | `Version::next_patch` | `next_patch()` | ✅ |
| `truncate(level='patch')` | `Version::truncate(TruncateLevel)` | `truncate(level='patch')` | ✅ |
| `Version.parse(s)` *(classmethod → tuple)* | `Version::parse(&str) -> Result<Version, _>` | — | ⚠️ different contract, see §9 |
| `precedence_key` *(property)* | `Version::cmp_with_build` (comparator) | — | ❌ see §9 |
| `Version.coerce(s)` | — | — | ❌ Phase 2 |
| `_build_precedence_key`, `_coerce`, `_validate_identifiers`, `_validate_kwargs` | internal equivalents | — | private; not part of the contract |
| `version_re`, `partial_version_re` | — | — | N/A — parser is hand-rolled, see §4 |

### 1.3 Dunder methods

| Python | Rust core | Bridge | Status |
| --- | --- | --- | --- |
| `__init__(version_string)` | `FromStr` / `Version::parse` | `Version(str)` | ✅ |
| `__init__(major=…, …)` | — | raises `NotImplementedError` | ❌ §9 |
| `__str__` | `Display` | `__str__` | ✅ |
| `__repr__` → `Version('1.2.3')` | — | `__repr__` | ✅ bridge-only |
| `__hash__` | `Hash` (derived) | `__hash__` | ✅ |
| `__eq__` / `__ne__` | `PartialEq` (derived) | `__richcmp__` | ✅ |
| `__lt__` / `__le__` / `__gt__` / `__ge__` | `PartialOrd` | `__richcmp__` | ✅ |
| `__cmp__` | — | via `compare()` | ✅ equivalent |
| `__iter__` | — | — | ❌ §9 |

### 1.4 Module-level functions

| Python | Rust core | Bridge | Status |
| --- | --- | --- | --- |
| `compare(v1, v2)` | `precedence_cmp` + `PartialEq` | `compare()` | ✅ returns `-1`/`0`/`1`/`NotImplemented` |
| `validate(s)` | `Version::parse(..).is_ok()` | `validate()` | ✅ |
| `match(spec, version)` | — | — | ❌ Phase 2 |

### 1.5 Rust-only additions

Not upstream API; added because Rust's trait system requires explicit
comparators where Python uses a property.

| Rust | purpose |
| --- | --- |
| `Version::precedence_cmp` | SemVer precedence comparator; equals Python's `__lt__` ordering |
| `Version::cmp_with_build` | equals Python's `precedence_key` sort order |
| `Version::identical` | named alias for `==` |
| `Version::new(major, minor, patch)` | convenience constructor |
| `TruncateLevel` | enum replacing upstream's string level |
| `ParseError`, `Field`, `Section` | typed errors; upstream raises bare `ValueError` |

---

## 2. Comparison rules

### 2.1 Python's operator matrix is internally inconsistent

For `1.0.0+a` vs `1.0.0+b` — differing **only** in build metadata:

| operator | Python | Rust port | source |
| --- | --- | --- | --- |
| `==` | `False` | `false` | `__eq__` compares build — `base.py:477` |
| `!=` | `True` | `true` | |
| `<` | `False` | `false` | `__lt__` uses `_cmp_precedence_key` — `base.py:493` |
| `>` | `False` | `false` | |
| `<=` | **`True`** | **`true`** | `base.py:498` |
| `>=` | **`True`** | **`true`** | `base.py:508` |

`<=` is true while `==` is false. That is not a total order, so **`Ord` is
deliberately not implemented** (D6). Verified across all 5041 corpus pairs and
by upstream's own `ComparisonTestCase.test_unordered`.

### 2.2 Precedence algorithm (SemVer 2.0.0 §11)

| step | rule | spec | implementation |
| --- | --- | --- | --- |
| 1 | major, then minor, then patch, numerically | §11.2 | `u64::cmp` |
| 2 | a prerelease ranks **below** its release | §11.3 | absent prerelease is a distinct arm returning `Greater`; upstream uses a `MaxIdentifier` sentinel |
| 3 | identifiers compared left to right | §11.4 | zip-compare |
| 4 | all-digit identifiers compare numerically | §11.4.1 | digit-count then lexicographic, after stripping leading zeros |
| 5 | other identifiers compare in ASCII order | §11.4.2 | `str::cmp` (byte-wise; identifiers are ASCII by construction) |
| 6 | numeric always ranks below alphanumeric | §11.4.3 | returns `Less` before inspecting values |
| 7 | more fields wins on an equal prefix | §11.4.4 | `len().cmp()` after the zip |
| 8 | build metadata ignored for precedence | §10 | not consulted by `precedence_cmp` |

Step 4 avoids `parse::<u64>()` deliberately: identifiers are unbounded in the
spec and in Python, so digit-count-then-lexicographic gives the same answer at
any length (D5).

### 2.3 Two sort orders

| Python | Rust | build metadata |
| --- | --- | --- |
| `sorted(versions)` → `__lt__` | `sort_by(Version::precedence_cmp)` | ignored |
| `sorted(versions, key=lambda v: v.precedence_key)` | `sort_by(Version::cmp_with_build)` | tie-breaker |

Asymmetry preserved: an absent **prerelease** sorts *last*, an absent **build**
sorts *first* — upstream uses a sentinel for the former and a plain tuple for
the latter.

---

## 3. Parser rules

Upstream regex (`base.py:81`):

```
^(\d+)\.(\d+)\.(\d+)(?:-([0-9a-zA-Z.-]+))?(?:\+([0-9a-zA-Z.-]+))?$
```

| rule | behavior | example | port |
| --- | --- | --- | --- |
| three numeric components required | `1.2` rejected | `1.2` → error | ✅ |
| components are digits only | `1.2.3a4` rejected | | ✅ |
| leading zeros rejected in core | `01.2.3` rejected | | ✅ |
| `0` alone is valid | `0.0.0` accepted | | ✅ |
| prerelease charset `[0-9a-zA-Z.-]` | `1.2.3-x-y.z` accepted | | ✅ |
| sections require ≥1 char | `1.2.3-` and `1.2.3+` **rejected** | | ✅ D3 |
| `+` cannot appear in a section | `1.2.3+a+b` rejected | | ✅ |
| empty identifiers rejected | `1.2.3-a..b` rejected | | ✅ |
| prerelease: no leading-zero numerics | `1.2.3-alpha.01` rejected | | ✅ |
| prerelease: leading zero OK if not all-digit | `1.2.3-0alpha` accepted | | ✅ D4 |
| build: leading zeros **allowed** | `1.2.3+01` accepted | | ✅ |
| **one trailing newline accepted** | `1.2.3\n` → `1.2.3` | | ✅ D7 |
| `1.2.3\n\n`, `1.2.3\r\n`, `\n1.2.3`, `1.2.3\nx` rejected | | | ✅ |

### 3.1 Why no regex dependency

The section separators cannot occur in any section to their left: the core is
digits and dots only, and neither the core nor the prerelease may contain `+`.
So the first `+` always begins build metadata and the first `-` in the remainder
always begins the prerelease — no backtracking is possible, and a linear split
is exactly equivalent. Keeps the crate at **zero dependencies** (D1).

### 3.2 The trailing-newline rule

Python's `$` (without `re.MULTILINE`) matches at end of string *or* immediately
before a single trailing newline. **This was found by differential testing, not
by reading the regex.** Boundary probed against `base.py`:

| input | upstream | port |
| --- | --- | --- |
| `"1.2.3\n"` | OK → `"1.2.3"` | same |
| `"1.2.3-alpha\n"` / `"1.2.3+b\n"` | OK | same |
| `"1.2.3\n\n"` / `"1.2.3\r\n"` | error | same |
| `"\n1.2.3"` / `"1.2.3\nx"` / `"1.2.3 \n"` / `"\n"` | error | same |
| `"01.2.3\n"` | `Invalid leading zero in major: '01.2.3\n'` | same, newline retained in payload |

---

## 4. Error behavior

Upstream raises a bare `ValueError` for everything; the message is the only
discriminator. The port uses a typed enum and the bridge flattens it back.

| condition | upstream message prefix | `ParseError` variant | bridge |
| --- | --- | --- | --- |
| empty string | `Invalid empty version string` | `Empty` | `ValueError` |
| shape mismatch | `Invalid version string` | `InvalidVersionString` | `ValueError` |
| leading zero, major | `Invalid leading zero in major` | `LeadingZero{Major}` | `ValueError` |
| leading zero, minor | `Invalid leading zero in minor` | `LeadingZero{Minor}` | `ValueError` |
| leading zero, patch | `Invalid leading zero in patch` | `LeadingZero{Patch}` | `ValueError` |
| empty identifier | `Invalid empty identifier` | `EmptyIdentifier` | `ValueError` |
| leading zero in identifier | `Invalid leading zero in identifier` | `LeadingZeroIdentifier` | `ValueError` |
| `Version(None)` | `Call either Version('1.2.3') or …` | — | `ValueError` (bridge) |
| value exceeds `u64` | *(no upstream equivalent)* | `NumericOverflow` | `ValueError` |

### 4.1 Error *ordering* is observable and preserved

`Version.parse` validates in four passes and raises on the first failure, so an
input with several defects must report the same one upstream reports:

1. regex shape → 2. leading zeros (major, minor, patch) → 3. `int()` →
4. identifiers (prerelease strict, build permissive)

| input | defects | reported |
| --- | --- | --- |
| `01.2.3-a..b` | leading zero **and** empty identifier | leading zero in major |
| `1.2.3-01.` | leading-zero identifier **and** empty identifier | leading-zero identifier |

The differential test compares error **kind**, not merely accept/reject, so this
ordering is enforced rather than assumed (D2).

---

## 5. Corpus statistics

`tools/gen_corpus.py` executes upstream `base.py` and records what it actually
does. `tests/differential.rs` asserts the port reproduces it.

| row | meaning | count | asserted | mismatches |
| --- | --- | --- | --- | --- |
| `U` | upstream test fixtures with provenance | 90 | 90 | 0 |
| `P` | parse outcome + `str()` | 154 | 151 + 3 divergences | 0 |
| `F` | full field breakdown | 92 | 89 + 3 skipped | 0 |
| `N` | `next_major`/`next_minor`/`next_patch` | 89 | 89 × 3 | 0 |
| `T` | `truncate` at 5 levels | 92 | 92 × 5 | 0 |
| `C` | pairwise comparison, 6 operators | 5041 | 5041 × 6 | 0 |
| | **total** | **5558** | **5558** | **0** |

- The `C` matrix is 71 × 71 versions; 5041 × 6 = **30,246** operator evaluations.
- 3 `N` rows are deliberately **not emitted**: `next_major()` would exceed
  `u64::MAX` there, and recording an expectation the port cannot meet would be a
  false record. X3 propagating into `next_*` (D9).
- Regenerating from upstream yields a **byte-identical** corpus.

### 5.1 Fixture provenance

13 fixture groups copied verbatim and proved identical to upstream by AST
comparison; generation aborts with exit 2 on any drift.

| file | class | attributes |
| --- | --- | --- |
| test_base.py | TopLevelTestCase | `versions`, `valid_strings`, `invalid_strings` |
| test_base.py | VersionTestCase | `versions`, `test_stable_ordering`, `test_bump_clean_versions`, `test_bump_prerelease_versions`, `test_truncate` |
| test_parsing.py | ParsingTestCase | `invalids`, `valids`, `valid_fields` |
| test_parsing.py | ComparisonTestCase | `order`, `unordered` |

Both verifiers were **negative-tested** — a verifier that cannot fail proves
nothing:

| injected corruption | detected |
| --- | --- |
| one character changed (`'1.1.3-rc4.5'` → `'…rc4.6'`) | yes, exit 2 |
| one tuple element dropped (`'v12.34.5'`) | yes, exit 2 |
| `unordered` group removed from corpus | yes, test fails and names the group |

---

## 6. Test coverage

### 6.1 Rust suite — 30 tests

| suite | count | covers |
| --- | --- | --- |
| unit (`src/version.rs`) | 23 | parsing, error ordering, `Display` round-trip, §11 precedence with semver.org examples, bump, truncate |
| differential (`tests/differential.rs`) | 7 | parse, fields, bump, truncate, comparison, fixture coverage, upstream `test_unordered` semantics |

### 6.2 Original Python suite — executed via the bridge

The **unmodified** upstream files, copied and SHA-256-verified before each run.

| file / class | methods | passing | unsupported | not attempted |
| --- | --- | --- | --- | --- |
| `test_parsing.py` `ParsingTestCase` | 3 | 2 | 1 | 0 |
| `test_parsing.py` `ComparisonTestCase` | 2 | 2 | 0 | 0 |
| `test_base.py` `TopLevelTestCase` | 4 | 3 | 1 | 0 |
| `test_base.py` `VersionTestCase` | 13 | 7 | 6 | 0 |
| `test_base.py` Spec/Coerce/SpecItem | 20 | 0 | 0 | 20 |
| `test_match.py`, `test_npm.py`, `test_spec.py` | 12 | 0 | 0 | 12 |
| `test_django.py` | 16 | 0 | 0 | 16 |
| **total** | **70** | **14** | **8** | **48** |

The 14 passing tests:

| test | what it pins |
| --- | --- |
| `ParsingTestCase.test_invalid` | rejection set, incl. `Version(None)` |
| `ParsingTestCase.test_simple` | `str()` round-trip |
| `ComparisonTestCase.test_comparisons` | ordering + `compare()` |
| `ComparisonTestCase.test_unordered` | the build-metadata matrix (§2.1) |
| `TopLevelTestCase.test_compare` | `compare()` returning `NotImplemented` |
| `TopLevelTestCase.test_validate_valid` / `_invalid` | `validate()` |
| `VersionTestCase.test_parsing` | field split, tuple types |
| `VersionTestCase.test_str` | `str()` and `repr()` |
| `VersionTestCase.test_compare_to_self` | reflexivity, cross-type inequality |
| `VersionTestCase.test_invalid_comparisons` | `TypeError` on `Version < str` |
| `VersionTestCase.test_bump_clean_versions` | bump on clean versions |
| `VersionTestCase.test_bump_prerelease_versions` | bump on prereleases |
| `VersionTestCase.test_truncate` | all five levels |

### 6.3 Anti-false-positive controls

A green run here would be worthless if it silently imported the Python original.
`source-original/tests/` contains an `__init__.py`, so a normal runner
invocation *would* put `source-original/` on `sys.path`. The runner therefore
refuses to report unless it proves Rust is under test:

| control | check |
| --- | --- |
| tests unmodified | SHA-256 of each copy vs original |
| not the Python original | extension `__file__` ends in `.pyd` |
| not the Python original | `Version.__str__` is a native `wrapper_descriptor`, not a function |
| no shadowing | `source-original` absent from `sys.path` |

---

## 7. Known divergences

Both are asserted in `tests/differential.rs::KNOWN_DIVERGENCES` with their exact
expected behavior, so if either ever *stops* diverging the suite fails.

| id | behavior | upstream | port | reachable by upstream tests |
| --- | --- | --- | --- | --- |
| **X2** | non-ASCII digits, e.g. `١.٢.٣` | accepted as `1.2.3` via `\d` / `str.isdigit()` | `InvalidVersionString` | **no** |
| **X3** | `major`/`minor`/`patch` magnitude | unbounded ints | `u64`; `NumericOverflow` beyond it | **no** |

X3 propagates into `next_*`: `next_major()` on a `u64::MAX` major would
overflow. Those corpus rows are skipped rather than falsely recorded (§5).

### 7.1 Evidence that neither is reachable

All 10 `.py` files under `source-original/tests/` scanned four ways:

| check | result |
| --- | --- |
| raw non-ASCII bytes | 0 hits |
| unicode escapes (`\u`, `\U`, `\N{`, `\x`, `chr(`, `unicodedata`) | 0 hits |
| every integer literal vs `u64::MAX` | 0 hits |
| every string literal, AST-evaluated, scanned for `Nd` chars and oversized digit runs | 0 hits |

Largest numeric value anywhere in the suite: **9999** (`test_base.py:524`,
`'1.9.9999'`) — about 1.8 × 10¹⁵ of headroom against `u64::MAX`.

The escape check mattered: `'١.٢.٣'` is pure ASCII on disk but
would exercise X2 at runtime. It does not appear.

---

## 8. Unsupported APIs

Calling any of these raises `NotImplementedError` with the reason, rather than
approximating upstream and passing for the wrong reason.

| API | upstream location | blocks | why not implemented |
| --- | --- | --- | --- |
| `partial=True` | `base.py:92` | 4 tests | deprecated upstream; out of Phase 1 scope; touches core parsing (`None` components, different `__str__` branch) |
| `Version(major=…, …)` | `base.py:84` | 1 test | keyword constructor; Phase 1 specified string parsing |
| `precedence_key` (property) | `base.py:461` | 1 test | doing it honestly means porting `MaxIdentifier`/`NumericIdentifier`/`AlphaIdentifier` with Python ordering semantics — see §10 |
| `__iter__` | `base.py:396` | 0 | trivial, but unused by any supported test |
| `Version.parse` (classmethod) | `base.py:304` | 0 | upstream returns a **component tuple**, not a `Version`; the Rust `Version::parse` deliberately returns `Result<Version>` |
| `Version.coerce` | `base.py:224` | 0 | Phase 2 |
| `compare` via `__cmp__` on instances | `base.py:465` | 0 | exposed as module-level `compare()` instead |
| `Spec`, `SimpleSpec`, `NpmSpec`, `SpecItem`, `Range`, `match()` | `base.py:514+` | 48 tests | Phase 2, explicitly out of scope |
| Django fields | `django_fields.py` | 16 tests | explicitly out of scope |

### 8.1 The one stub

`test_base.py`'s `SpecItemTestCase` **class body** evaluates
`base.SpecItem.KIND_EQUAL` at import time. Without that attribute the module
cannot import and all 10 of its Version-scoped tests become unrunnable.

`bridge/python/semantic_version/base.py` defines a `SpecItem` carrying **only**
the `KIND_*` string constants (verbatim from `base.py:517-528`); its `__init__`
raises `NotImplementedError`, so no SpecItem test can pass by accident. This is
an import shim, not an implementation.

---

## 9. Design decisions and rationale

| id | decision | rationale |
| --- | --- | --- |
| **D1** | Hand-rolled parser, no `regex` crate | separators cannot appear in sections to their left ⇒ no backtracking ⇒ linear split is exactly equivalent; keeps zero dependencies |
| **D2** | Preserve upstream's four-pass validation *order* | the error an input reports is observable behavior, not an implementation detail |
| **D3** | `1.2.3-` / `1.2.3+` are malformed, not empty sections | the regex quantifier is `+`, requiring ≥1 character |
| **D4** | `0alpha` legal, `01` not | `_has_leading_zero` requires the value be **all digits** |
| **D5** | Compare numeric identifiers without `u64` parsing | identifiers are unbounded in the spec and in Python; digit-count-then-lexicographic matches `int()` at any length |
| **D6** | `PartialEq` build-sensitive, `PartialOrd` not, **no `Ord`** | Python's operators are mutually inconsistent (§2.1); no total order can reproduce them. Knowingly violates `PartialOrd`'s consistency rule — a logic contract, not a safety one; nothing is `unsafe` |
| **D7** | Accept one trailing newline | Python's `$` matches before it; found by differential testing, boundary probed against `base.py` |
| **D8** | Import upstream fixtures verbatim, verify by AST | removes transcription risk; both verifiers negative-tested |
| **D9** | `next_*` / `truncate` ported; `truncate` takes an enum | enum makes upstream's `ValueError` for an unknown level unrepresentable; accepted levels identical, `Patch` still the default |
| **B1** | Bridge is a separate crate with its own workspace root | `git diff HEAD -- src/ Cargo.toml` is empty; core remains independently testable and unaware of the bridge |
| **B2** | PyO3 pinned to **0.24** | 0.25+ link CPython via rustc `raw-dylib`, needing GNU `dlltool` **and** an assembler; rustup ships dlltool but no `as.exe`, and pyo3-ffi 0.29 hard-codes raw-dylib on Windows with no opt-out. 0.24 links the stock import library |
| **B3** | No maturin | the `cdylib` loads directly once renamed `.pyd`; removes a dependency and a failure mode, and no wheel needs publishing |
| **B4** | Run **copies** of the upstream tests | `source-original/tests/__init__.py` would put the Python original on `sys.path` and shadow the bridge; copies are SHA-256-verified so "unmodified" is provable |
| **B5** | Refuse to report without provenance proof | a green run that tested the Python original would be worse than no run |
| **B6** | `test_stable_ordering` left unsupported | it only asserts two permutations sort identically, so *any* consistent key would pass it without reproducing `precedence_key`'s semantics — a green light earned dishonestly |

### 9.1 On D6, the highest-consequence decision

Three designs were possible; only one was chosen, and the rejected ones are
recorded because the trade-off is not obvious:

| option | `==` matches Python | `<`/`>` match Python | Rust contract | verdict |
| --- | --- | --- | --- | --- |
| A: `Eq`/`Ord` ignore build | ❌ | ✅ | clean | rejected — fails upstream `test_unordered` |
| B: `Eq` includes build, `Ord` tie-breaks on it | ✅ | ❌ | clean | rejected — violates SemVer §10 for `<` |
| **C: `PartialEq` + `PartialOrd`, no `Ord`** | ✅ | ✅ | knowingly bent | **chosen** |

Option A was the original implementation. Upstream's own
`ComparisonTestCase.test_unordered` would have failed it on every pair —
confirmation the change was necessary, not merely defensible.

Cost of C: `.sort()`, `.max()`, and `BTreeMap` are unavailable. That is the same
constraint Python has, which is why upstream exposes `precedence_key`.
