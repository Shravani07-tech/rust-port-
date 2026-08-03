# Engineering decisions

Canonical record for the Rust port of `rbarrois/python-semanticversion`.
Reference source: `source-original/semantic_version/base.py`.

`CHANGELOG.md` is the chronological log and refers to the IDs below. Where the
two ever disagree, **this file is authoritative**.

Every entry records: what the Python original does, what the Rust port does, and
why. Line references are to the upstream source as of commit `2cbbee3`.

**Guiding principle:** the objective is behavioral equivalence with the Python
original, not idiomatic Rust. Where the two conflict, Python wins and the
deviation is documented. Several choices below are deliberately
counter-idiomatic; read D6 before touching comparison behavior.

---

## D1. Parsing follows `Version.parse(version_string, partial=False)`

The upstream regex
`^(\d+)\.(\d+)\.(\d+)(?:-([0-9a-zA-Z.-]+))?(?:\+([0-9a-zA-Z.-]+))?$`
is hand-rolled rather than taken as a `regex` dependency, keeping the crate at
zero dependencies.

This is sound because the section separators cannot occur in any section to
their left: the numeric core is digits and dots only, and neither the core nor
the prerelease may contain `+`. So the first `+` always starts build metadata,
and the first `-` in what remains always starts the prerelease. No backtracking
is possible, so a linear split is exactly equivalent to the regex.

## D2. Error *ordering* is part of the observable behavior

`Version.parse` validates in four passes and raises on the first failure. An
input with several defects must report the same one Python reports. Order
preserved:

1. regex shape
2. leading zeros — major, then minor, then patch
3. `int()` conversion
4. identifiers — prerelease with `allow_leading_zeroes=False`, build with `True`

Consequence: `01.2.3-a..b` is a leading-zero error, not an empty-identifier
error. The differential test compares error *kind*, not just accept/reject, so
this ordering is enforced rather than assumed.

## D3. `+` quantifier on the optional groups

`1.2.3-` and `1.2.3+` are rejected as malformed, not treated as empty sections.
Matches the regex, which requires one-or-more identifier characters after the
separator.

## D4. `_has_leading_zero` requires an all-digit value

`0alpha` is a legal prerelease identifier; `01` is not. Ported literally from
`base.py::_has_leading_zero`, which requires the value to be non-empty, start
with `'0'`, be **all digits**, and not be exactly `"0"`.

## D5. Prerelease/build numeric identifiers are compared without `u64` parsing

Digit-count-then-lexicographic comparison, after stripping leading zeros. Gives
the same answer as `int()` for any length, so arbitrarily long numeric
identifiers keep working, as they do in Python. Leading-zero stripping matches
Python's `int('007') == 7` for hand-constructed values; parsing already rejects
them in the prerelease.

This is why X3 affects only `major`/`minor`/`patch` and not identifiers.

## D6. Comparison model: `PartialEq` + `PartialOrd`, deliberately no `Ord`

**This is the most important decision in the port. Read it before changing any
comparison behavior.**

Upstream's operators are mutually inconsistent. `__eq__`
([base.py:477](../source-original/semantic_version/base.py#L477)) compares build;
`__lt__`/`__le__`/`__gt__`/`__ge__`
([base.py:493-511](../source-original/semantic_version/base.py#L493-L511))
compare `_cmp_precedence_key`, which excludes it
([base.py:440-446](../source-original/semantic_version/base.py#L440-L446)).

For `1.0.0+a` vs `1.0.0+b` Python yields:

| `==` | `!=` | `<` | `>` | `<=` | `>=` |
| --- | --- | --- | --- | --- | --- |
| False | True | False | False | **True** | **True** |

That is not a total order. Rust's `Ord` contract cannot represent it. The port
reproduces it exactly:

- `PartialEq`/`Eq`/`Hash` are **derived** — all fields including `build`,
  matching `__eq__` and `__hash__`
  ([base.py:419](../source-original/semantic_version/base.py#L419)).
- `PartialOrd::partial_cmp` returns `Some(precedence_cmp(..))`, ignoring build,
  matching `__lt__` and friends.
- `Ord` is **not** implemented.

**Cost, accepted knowingly.** This violates `PartialOrd`'s documented
consistency rule (`a == b` iff `partial_cmp(a, b) == Some(Equal)`) — because
Python's own operators violate it. It is a logic contract, not a safety one;
nothing in the crate is `unsafe`. `.sort()`, `.max()`, and `BTreeMap` are
unavailable, which is the same constraint Python has, and is why upstream
exposes a `precedence_key` property.

Use `sort_by` with:

- `Version::precedence_cmp` — matches Python's `sorted()`, which calls `__lt__`
  and ignores build.
- `Version::cmp_with_build` — matches Python's `precedence_key` property, which
  breaks ties on build. Note the asymmetry: an absent *build* sorts **first**
  here, the opposite of the prerelease rule, because upstream uses a plain tuple
  there with no `MaxIdentifier` sentinel.

**Two independent confirmations that this is correct, not merely defensible:**

1. `differential_comparison_matches_python` — all six operators match upstream
   across **3600/3600** pairs.
2. Upstream's own suite tests it directly.
   `tests/test_parsing.py:127-140` (`test_unordered`) asserts exactly this
   matrix over `1.0.0-rc.1` vs `1.0.0-rc.1+build.1`, `1.0.0` vs `1.0.0+0.3.7`,
   and four `1.3.7+build*` variants. An earlier design in which `Eq` ignored
   build would have failed `assertFalse(v1 == v2)` on every pair.

## D7. One trailing newline is accepted

**Found by the differential harness, not anticipated by reading the source.**

Python's `$` (without `re.MULTILINE`) matches at end of string *or* immediately
before a single trailing newline, so upstream accepts `"1.2.3\n"` and `str()`
returns `"1.2.3"`. Probed against `base.py` to fix the exact boundary:

```
"1.2.3\n"       -> OK, str "1.2.3"
"1.2.3-alpha\n" -> OK          "1.2.3+b\n" -> OK
"1.2.3\n\n"     -> ERR         "1.2.3\r\n" -> ERR
"\n1.2.3"       -> ERR         "1.2.3\nx"  -> ERR
"1.2.3 \n"      -> ERR         "\n"        -> ERR
"01.2.3\n"      -> ERR "Invalid leading zero in major: '01.2.3\n'"
```

Implemented as `s.strip_suffix('\n')` before structural parsing, with error
payloads retaining the **original** string — upstream formats
`%r % version_string`, so the newline stays in the message.

This preserves Python behavior because the strip is applied only where `$` would
have matched, and every other newline placement still falls through to the same
rejection path.

## D8. Upstream fixtures imported verbatim, and verified

All Phase 1 fixture lists are copied literally into `tools/gen_corpus.py` — not
normalised, not regenerated, not simplified — and then **proved** identical to
the originals by `verify_fixtures()`, which AST-parses the upstream test files
and compares literal-for-literal. Any transcription error or upstream drift
aborts generation with exit code 2.

The AST evaluator handles `NotImplemented` (a `Name` node) and negative numbers
(a `UnaryOp`), both of which appear in `TopLevelTestCase.versions` and both of
which `ast.literal_eval` rejects.

Groups imported (10, all verified):

| file | class | attributes |
| --- | --- | --- |
| test_base.py | TopLevelTestCase | `versions`, `valid_strings`, `invalid_strings` |
| test_base.py | VersionTestCase | `versions`, `test_stable_ordering` |
| test_parsing.py | ParsingTestCase | `invalids`, `valids`, `valid_fields` |
| test_parsing.py | ComparisonTestCase | `order`, `unordered` |

`test_stable_ordering`'s strings live inside a method body rather than a class
attribute, so they are verified by extracting every string constant from that
function.

The generator emits fixtures as `U` rows carrying provenance;
`corpus_covers_every_upstream_fixture` asserts the expected group set, a pinned
fixture count, that every fixture reaches the parse corpus, and that every
parseable one reaches the comparison matrix.

**Both verifiers were negative-tested**, because a verifier that cannot fail is
worthless:

| corruption | detected |
| --- | --- |
| one character changed in a fixture string (`'1.1.3-rc4.5'` → `'1.1.3-rc4.6'`) | yes, exit 2 |
| one element dropped from a fixture tuple (`'v12.34.5'`) | yes, exit 2 |
| `unordered` fixture group dropped from the corpus | yes, test fails and names the group |

Also added `F` rows — full field breakdowns (major/minor/patch plus prerelease
and build identifier lists), mirroring `VersionTestCase.test_parsing`.
Previously only the `str()` round-trip was checked, which could mask a mis-split
identifier list that happened to re-render correctly.

### Deliberately not ported

Recorded in `gen_corpus.py` so the exclusions are reviewable:

| fixture | reason |
| --- | --- |
| `VersionTestCase.partial_versions` | `partial=True`, deprecated upstream, out of Phase 1 scope |
| `VersionTestCase.test_hash` | exercises `partial=True` |
| `VersionTestCase.test_invalid_comparisons` | compares `Version` to `str`; Rust rejects that at compile time, so there is no runtime `TypeError` to reproduce |
| `ParsingTestCase.invalids[0]` (`None`) | hits upstream's "Call either `Version('1.2.3')` or `Version(major=1, ...)`" branch; no `FromStr` equivalent |
| `ParsingTestCase.valid_fields` kwargs construction | the kwargs constructor is not part of Phase 1; only the text side is used |
| `TopLevelTestCase.matches`, all `SpecItem`/`Coerce`/`Spec` fixtures | Spec matching, Phase 2 |

## D9. `next_major`/`next_minor`/`next_patch` and `truncate`

Ported from `base.py:133-222`. These are `Version` methods, so they are Phase 1
scope, and upstream tests them in `test_bump_clean_versions`,
`test_bump_prerelease_versions`, and `test_truncate`.

The behavior that is easy to get wrong, preserved exactly: **a prerelease of an
already-clean component bumps *to* that component rather than past it.**

| version | `next_major` | `next_minor` | `next_patch` |
| --- | --- | --- | --- |
| `1.0.0+build` | 2.0.0 | 1.1.0 | 1.0.1 |
| `1.0.0-pre+build` | **1.0.0** | **1.0.0** | **1.0.0** |
| `1.1.0-pre+build` | 2.0.0 | **1.1.0** | **1.1.0** |
| `1.0.1-pre+build` | 2.0.0 | 1.1.0 | **1.0.1** |

All three always drop prerelease and build, because upstream constructs the
result via the kwargs constructor without passing either.

`truncate` takes a `TruncateLevel` enum rather than upstream's string. This
makes the `ValueError` for an unrecognised level (`base.py:222`)
unrepresentable, so there is no runtime failure to reproduce; the accepted
levels and their semantics are otherwise identical, and `Patch` is the default
as upstream.

**X3 propagates into `next_*`.** `next_major()` on a version whose major is
`u64::MAX` would overflow. The corpus generator skips emitting rows for those
inputs rather than recording an expectation the port cannot meet; 3 rows are
skipped on the current corpus.

Verified by `differential_next_matches_python` (89 versions × 3 methods) and
`differential_truncate_matches_python` (92 versions × 5 levels), both recorded
from upstream.

## Bridge decisions (B1–B6)

The PyO3 bridge carries its own decisions — crate isolation, the PyO3 version
pin, why maturin is unnecessary, and the controls that stop the upstream test
run from producing a false positive. They are tabulated in
[EQUIVALENCE_REPORT.md §9](EQUIVALENCE_REPORT.md) and explained in
[BRIDGE.md](BRIDGE.md), and are not repeated here.

---

# Known divergences from Python

Both are asserted explicitly in `tests/differential.rs::KNOWN_DIVERGENCES` with
the exact expected divergence, so if either ever *stops* diverging the test
fails rather than silently drifting.

## X1. RESOLVED

Superseded by D6. `==` now matches `__eq__` exactly.

## X2. Non-ASCII digits are rejected

Python's `\d` and `str.isdigit()` match non-ASCII digits, so upstream accepts
`١.٢.٣` as `1.2.3`. The port is ASCII-only, per the SemVer 2.0.0 grammar.

## X3. `u64` bounds on `major`/`minor`/`patch`

Python's ints are unbounded; `18446744073709551616.0.0` parses upstream and
returns `ParseError::NumericOverflow` here. Affects only the three core
components — see D5. Fixable by switching to a bignum or string-backed
comparison, at the cost of the `u64` field types Phase 1 specifies.

## Why both are accepted as permanent

The original test suite was scanned for coverage of either behavior — all 10
`.py` files under `source-original/tests/`, checked four ways:

1. raw non-ASCII bytes
2. unicode escape sequences (`\u`, `\U`, `\N{`, `\x`, `chr(`, `unicodedata`) —
   these would produce non-ASCII digits at runtime from pure-ASCII source, so a
   byte scan alone would miss them
3. every integer literal, compared against `u64::MAX`
4. every string literal, AST-evaluated, then scanned for `Nd`-category
   characters and for digit runs exceeding `u64::MAX`

**Result: zero hits for either.** The largest numeric value anywhere in the
suite is `9999` (`test_base.py:524`, `'1.9.9999'`, a `Spec`-matching fixture),
leaving roughly 1.8e15 of headroom against `u64::MAX`.

Neither divergence is reachable by upstream's tests, and both fixes are costly:
X2 means abandoning the SemVer grammar to chase a Python `re` quirk, X3 means
abandoning the `u64` field types Phase 1 specifies.
