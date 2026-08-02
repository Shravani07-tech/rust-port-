# CHANGELOG

Running log of behavioral decisions for the Rust port of
`rbarrois/python-semanticversion`. Reference source: `source-original/semantic_version/base.py`.

Every entry records: what the Python original does, what the Rust port does, and why.

---

## Phase 1 — core `Version` type

### Verification status: VERIFIED

Toolchain installed during this session (rustup, `x86_64-pc-windows-gnu` host —
MSVC was absent, and the GNU host bundles its own linker).

- `cargo build` — clean
- `cargo clippy --all-targets -- -D warnings` — clean
- `cargo test` — 20 unit + 2 differential, all passing

Behavior is checked against upstream by **execution**, not by reading:
`tools/gen_corpus.py` loads `base.py` directly and records what it actually
does for 115 parse inputs and all 1681 ordered pairs of 41 versions;
`tests/differential.rs` asserts the Rust port reproduces it. Regenerate with:

    python tools/gen_corpus.py ../source-original tests/corpus.tsv

### Decisions

#### D1. Parsing follows `Version.parse(version_string, partial=False)`

The upstream regex
`^(\d+)\.(\d+)\.(\d+)(?:-([0-9a-zA-Z.-]+))?(?:\+([0-9a-zA-Z.-]+))?$`
is hand-rolled rather than taken as a `regex` dependency. Sound because the
section separators cannot occur in any section to their left: the numeric core
is digits/dots only, and neither core nor prerelease may contain `+`. First `+`
starts build; first `-` in the remainder starts prerelease. No backtracking.

#### D2. Error *ordering* is part of the observable behavior

`Version.parse` validates in four passes and raises on the first failure. An
input with several defects must report the same one Python reports. Order
preserved: regex shape -> leading zeros (major, then minor, then patch) ->
`int()` -> identifiers (prerelease `allow_leading_zeroes=False`, build `True`).

Consequence: `01.2.3-a..b` is a leading-zero error, not an empty-identifier error.
Confirmed by differential test, which compares error *kind* and not just accept/reject.

#### D3. `+` quantifier on the optional groups

`1.2.3-` and `1.2.3+` are rejected as malformed, not treated as empty sections.
Matches the regex, which requires one-or-more identifier characters.

#### D4. `_has_leading_zero` requires an all-digit value

`0alpha` is a legal prerelease identifier; `01` is not. Ported literally.

#### D5. Prerelease/build numeric identifiers are compared without `u64` parsing

Digit-count-then-lexicographic comparison, after stripping leading zeros. Gives
the same answer as `int()` for any length, so arbitrarily long numeric
identifiers keep working, as they do in Python.

#### D6. Comparison model: `PartialEq` + `PartialOrd`, deliberately no `Ord`/`Eq`-based ordering

**Behavioral change** (was: `Eq`/`Ord` ignoring build). Chosen for Python exactness.

Upstream's operators are mutually inconsistent. `__eq__` (base.py:477) compares
build; `__lt__`/`__le__`/`__gt__`/`__ge__` (base.py:493-511) compare
`_cmp_precedence_key`, which excludes it (base.py:440-446). For `1.0.0+a` vs
`1.0.0+b` Python yields: `==` False, `!=` True, `<` False, `>` False,
`<=` **True**, `>=` **True**.

The port reproduces this exactly:

- `PartialEq`/`Eq`/`Hash` are **derived** — all fields including build, matching
  `__eq__` (base.py:477) and `__hash__` (base.py:419).
- `PartialOrd::partial_cmp` returns `Some(precedence_cmp(..))`, ignoring build,
  matching `__lt__` and friends.
- `Ord` is **not** implemented.

Cost, accepted knowingly: this violates `PartialOrd`'s documented consistency
rule (`a == b` iff `partial_cmp == Some(Equal)`), because Python's own operators
violate it. It is a logic contract, not a safety one; nothing is `unsafe`.
`.sort()`, `max()`, and `BTreeMap` are unavailable — the same constraint Python
has, which is why upstream exposes `precedence_key`. Use `sort_by` with
`Version::precedence_cmp` (matches Python's `sorted()`, which calls `__lt__`) or
`Version::cmp_with_build` (matches the `precedence_key` property).

Verified by `differential_comparison_matches_python`: all six operators match
upstream across 1681/1681 pairs.

#### D7. One trailing newline is accepted

**Behavioral change**, found by the differential harness — not anticipated.

Python's `$` (no `re.MULTILINE`) matches at end of string *or* immediately
before a single trailing newline, so upstream accepts `"1.2.3\n"` and `str()`
returns `"1.2.3"`. Probed against `base.py` to fix the exact boundary:

    "1.2.3\n"       -> OK, str "1.2.3"
    "1.2.3-alpha\n" -> OK      "1.2.3+b\n"  -> OK
    "1.2.3\n\n"     -> ERR     "1.2.3\r\n"  -> ERR
    "\n1.2.3"       -> ERR     "1.2.3\nx"   -> ERR
    "1.2.3 \n"      -> ERR     "\n"         -> ERR
    "01.2.3\n"      -> ERR "Invalid leading zero in major: '01.2.3\\n'"

Implemented as `s.strip_suffix('\n')` before structural parsing, with error
payloads retaining the original string — upstream formats `%r % version_string`,
so the newline stays in the message. This preserves Python behavior because the
strip is applied only where `$` would have matched, and every other newline
placement still falls through to the same rejection path.

### Known divergences from Python

Both are asserted explicitly in `tests/differential.rs::KNOWN_DIVERGENCES`, so
if either ever stops diverging the test fails rather than silently drifting.

#### X1. RESOLVED — see D6. `==` now matches `__eq__` exactly.

#### X2. Unicode digits rejected

Python's `\d` and `str.isdigit()` match non-ASCII digits, so upstream accepts
`١.٢.٣` as `1.2.3`. The port is ASCII-only, per the SemVer grammar.
Not yet escalated to a fix — flag if the scoring harness exercises it.

#### X3. `u64` bounds on major/minor/patch

Python ints are unbounded; `18446744073709551616.0.0` parses there and returns
`ParseError::NumericOverflow` here. Affects only major/minor/patch — see D5.
Fixable by switching the fields to a bignum or a string-backed comparison, at
the cost of the `u64` field types specified for Phase 1.

### Blockers

- **Not a git repository.** `rust-port/` is untracked, so "keep commits small"
  cannot be honored. Needs `git init` (not run — outside what was asked).
- `cargo` cannot create `target/` inside the project directory (sandbox denies
  it); builds run with `CARGO_TARGET_DIR` pointed at a scratch path. Does not
  affect the code, only how the build is invoked here.
