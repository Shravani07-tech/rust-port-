# Demo package

Presentation material for the Rust port of `rbarrois/python-semanticversion`.
Phase 1: the core `Version` type.

**One-line pitch:** a Rust port whose correctness is established by *executing
the original Python implementation* — 5558 recorded behaviors and 14 of the
original project's own tests, running unmodified against Rust.

---

## 1. Three-minute demo script

> Two terminals ready. Left: repo root. Right: for the bridge run.
> Timings are cumulative.

### 0:00 — 0:20 · The claim

> "This is a Rust port of python-semanticversion. The interesting part isn't the
> parser — it's how we know it matches. Most ports are validated against what
> someone *thinks* the original does. This one is validated by running the
> original."

### 0:20 — 1:05 · The hardest problem *(run: `cargo run --example demo`)*

> Scroll to section 4.

> "Python's own comparison operators are mutually inconsistent. For two versions
> differing only in build metadata: `==` is False, but `<=` and `>=` are both
> True. That is not a total order — no `Ord` implementation can produce it.
>
> So we deliberately don't implement `Ord`. `PartialEq` compares build, matching
> `__eq__`; `PartialOrd` ignores it, matching `__lt__`. All six operators match
> Python exactly. The cost is that `.sort()` doesn't work — which is exactly
> Python's constraint too, and why it ships a `precedence_key`.
>
> My first design got this wrong. I had `Eq` ignore build, which is the
> spec-correct, idiomatic choice — and upstream's own `test_unordered` would
> have failed it on every pair."

### 1:05 — 1:50 · Proof *(run: `.\bridge\build_and_test.ps1`)*

> "A minimal PyO3 bridge runs the original test files — unmodified, SHA-256
> verified before each run. 14 run, 14 passed.
>
> The subtle risk: `source-original/tests/` has an `__init__.py`, so a normal
> test runner puts the *Python* implementation on `sys.path` and you get a green
> run that proves nothing. So the runner refuses to report unless it can prove
> Rust is under test — the extension is a `.pyd`, `Version.__str__` is a native
> slot wrapper, and source-original isn't importable.
>
> Behind that: 5558 recorded behaviors, including 30,246 operator comparisons.
> Zero mismatches."

### 1:50 — 2:25 · What differential testing found

> Scroll demo to section 2.

> "`"1.2.3\n"` parses successfully — because Python's `$` matches before a single
> trailing newline. I did not find that by reading the regex; the harness found
> it. Then I probed the boundary against the real implementation: two newlines
> fails, `\r\n` fails, a leading newline fails, and the error message keeps the
> newline. That's the whole argument for differential testing over careful
> reading."

### 2:25 — 2:50 · Honesty *(demo section 7)*

> "Two known divergences: non-ASCII digits, and `u64` bounds. Both deliberate,
> both *asserted as divergences* — if either ever stops diverging, the suite
> fails. I scanned all 10 upstream test files four ways to confirm neither is
> reachable.
>
> Eight more upstream tests are reported unsupported rather than made to pass.
> One of them, `test_stable_ordering`, I could trivially make pass with any
> sortable key — but that would be a green light earned dishonestly."

### 2:50 — 3:00 · Close

> "Zero dependencies in the core. 30 Rust tests, 14 upstream Python tests, 5558
> differential cases, and every design decision written down with its rationale
> — including the one I got wrong."

**Fallback if the bridge won't build on the demo machine:** show
`BRIDGE.md` results table and run `cargo test` instead. The Rust suite needs no
Python.

---

## 2. Judge Q&A — 20 questions

**Q1. Did you actually run the original Python tests, or just claim equivalence?**
Actually ran them. 14 run, 14 passed, via a PyO3 bridge. The files are copied
byte-for-byte and SHA-256-verified before each run; they are never modified.

**Q2. How do I know the tests weren't accidentally run against Python?**
The runner refuses to report unless three checks pass: the extension's `__file__`
ends in `.pyd`, `Version.__str__` is a native `wrapper_descriptor` rather than a
Python function, and `source-original` is absent from `sys.path`. That last one
matters — `tests/__init__.py` upstream would otherwise shadow the bridge.

**Q3. Why only 14 of 70 tests?**
22 are Version-scoped; the other 48 need Spec/SimpleSpec/NpmSpec/Range/coerce
(Phase 2) or Django, both explicitly out of scope. Of the 22, 14 pass and 8 are
reported as unsupported.

**Q4. Why isn't `Ord` implemented? That looks like an omission.**
It's deliberate and it's the central decision. Python's operators are mutually
inconsistent on build metadata (`==` False while `<=` is True), which no total
order can express. Implementing `Ord` would force a divergence from Python.
Documented as D6.

**Q5. Doesn't that break `sort()`?**
Yes — and that's Python's constraint too, which is why upstream exposes
`precedence_key`. We provide `Version::precedence_cmp` (matches Python's
`sorted()`) and `Version::cmp_with_build` (matches `precedence_key`) for use
with `sort_by`.

**Q6. Isn't skipping `Ord` a contract violation?**
It bends `PartialOrd`'s documented consistency rule, knowingly, and it's
recorded as such. It's a logic contract, not a safety one — nothing in the crate
is `unsafe`. The alternative was diverging from the library we're porting.

**Q7. What is the differential corpus, exactly?**
`tools/gen_corpus.py` loads upstream `base.py`, runs 154 inputs through it, and
records the actual results — parse outcome, error kind, field split, bump,
truncation, and all 5041 pairwise comparisons. The Rust suite asserts it
reproduces that recording. The oracle is upstream itself.

**Q8. Couldn't the corpus just encode your own misunderstanding?**
No — it's generated by *executing* Python, not by writing down expectations. The
fixtures inside it are copied verbatim from upstream's test files and verified
identical by AST comparison. Both verifiers were negative-tested: a
one-character change and a dropped element are both detected.

**Q9. What's the most interesting bug you found?**
`"1.2.3\n"` parses successfully upstream, because Python's `$` matches before a
single trailing newline. Found by the harness, not by reading. I then probed the
exact boundary — `\n\n`, `\r\n`, leading, embedded all reject, and the error
payload retains the newline.

**Q10. Why a hand-rolled parser instead of the `regex` crate?**
The section separators can't appear in any section to their left, so no
backtracking is possible and a linear split is exactly equivalent to the regex.
That keeps the core at zero dependencies.

**Q11. Why not just use the existing `semver` crate?**
The goal isn't "a SemVer library" — it's behavioral equivalence with this
specific Python library, including its quirks: the newline acceptance, the
inconsistent operators, the exact error precedence. A spec-conformant crate
would get several of those wrong on purpose.

**Q12. How much faster is it than Python?**
Medians over 7 runs on identical inputs and hardware: parsing roughly an order
of magnitude, comparison roughly two, `next_major` roughly three. Don't quote
tighter than that — the development machine is a 2-core mobile CPU and run-to-run
spread reached ~300%. The `next_major` gap is partly because Python re-validates
on construction. Full method and caveats in §7.

**Q13. What are the known divergences?**
Two. Non-ASCII digits (Python accepts `١.٢.٣` via `\d`; we're ASCII-only per the
SemVer grammar), and `u64` bounds on major/minor/patch (Python's ints are
unbounded). Both are asserted *as divergences*, so they fail the suite if they
ever stop diverging.

**Q14. Aren't those divergences a correctness problem?**
They're a deliberate trade-off, and neither is reachable by the original test
suite — I verified that by scanning all 10 test files four ways, including for
escape-encoded Unicode that a byte scan would miss. Largest number anywhere in
the suite is 9999.

**Q15. You said 8 tests are "unsupported" — why not just make them pass?**
Because they need features I chose not to implement in scope (`partial=True`,
kwargs constructor). One of them, `test_stable_ordering`, only checks that two
permutations sort identically — *any* consistent key passes it without
reproducing `precedence_key`'s semantics. Making it green would be dishonest.

**Q16. You added a `SpecItem` stub. Isn't that implementing Spec?**
No. `SpecItemTestCase`'s class body dereferences `base.SpecItem.KIND_EQUAL` at
import time, so without it the module can't import and all 10 of its
Version-scoped tests become unrunnable. The stub carries only the string
constants; its `__init__` raises. No SpecItem test can pass by accident.

**Q17. How is the bridge isolated from the core?**
Separate crate, own workspace root, no version logic — it only translates.
`git diff HEAD -- src/ Cargo.toml` is empty, and the 30-test core suite passes
independently with no knowledge the bridge exists.

**Q18. Why PyO3 0.24 and not the latest?**
0.25+ link CPython through rustc's `raw-dylib`, which on this
`x86_64-pc-windows-gnu` host needs GNU `dlltool` *and* an assembler. rustup ships
dlltool but no `as.exe`, and pyo3-ffi hard-codes raw-dylib on Windows with no
opt-out. 0.24 links the stock import library instead. On an MSVC host the pin
can be relaxed.

**Q19. Did you modify the original repository at all?**
No. `git status --porcelain` in `source-original` is empty. The generator loads
`base.py` by path via `importlib` rather than importing the package, so no
import redirection was needed either.

**Q20. What did you get wrong, and what would you do next?**
I initially had `Eq` ignore build metadata — spec-correct and idiomatic, and
upstream's own `test_unordered` would have failed it. Differential testing
caught the newline rule I'd missed by reading. Next: `partial=True`, which
unlocks 4 more upstream tests, then Phase 2 Spec matching.

---

## 3. Architecture

```mermaid
flowchart TB
    subgraph UP["source-original (never modified)"]
        BASE["semantic_version/base.py<br/>reference implementation"]
        UTESTS["tests/test_base.py<br/>tests/test_parsing.py"]
    end

    subgraph CORE["Core crate - zero dependencies"]
        VER["src/version.rs<br/>Version, ParseError, TruncateLevel<br/>23 unit tests"]
    end

    subgraph VALID["Validation"]
        GEN["tools/gen_corpus.py<br/>executes base.py, verifies fixtures by AST"]
        CORPUS[("tests/corpus.tsv<br/>5558 recorded cases")]
        DIFF["tests/differential.rs<br/>7 differential tests"]
    end

    subgraph BRIDGE["Bridge - separate crate, no logic"]
        PYO3["bridge/src/lib.rs<br/>PyO3 translation layer"]
        PYD["_semver_rs.pyd"]
        SHIM["bridge/python/semantic_version/<br/>__init__.py + base.py shim"]
        RUNNER["run_upstream_tests.py<br/>SHA-256 + provenance checks"]
    end

    BASE -->|executed, behavior recorded| GEN
    UTESTS -->|fixtures copied verbatim, AST-verified| GEN
    GEN --> CORPUS
    CORPUS --> DIFF
    VER --> DIFF
    VER --> PYO3
    PYO3 --> PYD
    PYD --> SHIM
    SHIM --> RUNNER
    UTESTS -->|copied byte-for-byte| RUNNER
    RUNNER -->|14 run, 14 passed| RESULT["Upstream tests<br/>green against Rust"]
    DIFF -->|0 mismatches| RESULT2["5558 cases<br/>equivalent"]

    style CORE fill:#1a4d2e,stroke:#4ade80,color:#fff
    style UP fill:#4a3a1a,stroke:#fbbf24,color:#fff
    style BRIDGE fill:#1e3a5f,stroke:#60a5fa,color:#fff
    style VALID fill:#3f2a4d,stroke:#c084fc,color:#fff
```

**Two independent evidence paths.** The corpus proves equivalence *from Rust's
side* (5558 recorded behaviors). The bridge proves it *from Python's side*
(upstream's own tests). Neither depends on the other.

---

## 4. Repository walkthrough

25 tracked files across core, validation, bridge, examples, and docs.

| path | lines | what it is |
| --- | --- | --- |
| `src/version.rs` | 915 | **Start here.** `Version`, `ParseError`, `TruncateLevel`, plus 23 unit tests. All the logic. |
| `src/lib.rs` | 6 | Crate root, re-exports. |
| `tests/differential.rs` | 431 | 7 tests asserting against recorded Python behavior. |
| `tests/corpus.tsv` | 5558 rows | Generated record of what upstream actually does. Committed so tests need no Python. |
| `tools/gen_corpus.py` | 470 | Executes `base.py`; copies upstream fixtures verbatim and verifies them by AST. |
| `bridge/src/lib.rs` | 216 | PyO3 translation layer. No version logic. |
| `bridge/python/semantic_version/` | 45 | Shim so `import semantic_version` resolves to Rust. |
| `bridge/run_upstream_tests.py` | 143 | Runs upstream tests with SHA-256 and provenance guards. |
| `examples/demo.rs` | 171 | Seven-part runnable tour. |
| `examples/bench.rs` | 107 | Dependency-free micro-benchmark. |

### Documents, in reading order

| doc | read it for |
| --- | --- |
| `README.md` | build, test, usage, the `Ord` warning |
| `EQUIVALENCE_REPORT.md` | the full evidence: API map, rules, corpus, coverage |
| `DECISIONS.md` | why each choice was made (D1–D9, X1–X3) |
| `BRIDGE.md` | the PyO3 bridge and upstream test results |
| `FINAL_REPORT.md` | release audit and submission checklist |
| `CHANGELOG.md` | chronological log |

### Fastest path to judging it

```sh
cargo test                      # 30 tests
cargo run --example demo        # see the behavior
.\bridge\build_and_test.ps1     # 14 upstream Python tests
```

---

## 5. Feature checklist

### Implemented

| feature | status | evidence |
| --- | --- | --- |
| SemVer 2.0.0 parsing | ✅ | 154 corpus inputs, 0 mismatches |
| Upstream error *kinds* and their ordering | ✅ | corpus compares error kind, not just accept/reject |
| `Display` / `str()` round-trip | ✅ | exact for every parsed input |
| SemVer §11 precedence | ✅ | 5041 pairs × 6 operators |
| Python's exact operator matrix | ✅ | incl. `<=` true while `==` false |
| Trailing-newline acceptance | ✅ | D7, boundary probed |
| `next_major` / `next_minor` / `next_patch` | ✅ | 89 versions × 3 |
| `truncate` (5 levels) | ✅ | 92 versions × 5 |
| Field access (`major`…`build`) | ✅ | tuples, matching Python's types |
| `compare()` / `validate()` | ✅ | incl. `NotImplemented` return |
| `__repr__`, `__hash__`, rich comparison | ✅ | via bridge |
| Python importability | ✅ | PyO3 bridge |
| Zero dependencies (core) | ✅ | empty `[dependencies]` |

### Not implemented

| feature | why |
| --- | --- |
| `partial=True` | deprecated upstream; out of Phase 1 |
| Kwargs constructor | Phase 1 specified string parsing |
| `precedence_key` property | needs the identifier wrapper classes to do honestly |
| `__iter__`, `Version.parse` classmethod, `coerce` | unused by any supported test / Phase 2 |
| `Spec`, `SimpleSpec`, `NpmSpec`, `SpecItem`, `Range`, `match()` | Phase 2, explicitly out of scope |
| Django integration | explicitly out of scope |

---

## 6. Limitations

**Stated plainly, not buried.**

| # | limitation | impact |
| --- | --- | --- |
| 1 | Non-ASCII digits rejected (X2) | Python accepts `١.٢.٣`. Unreachable by upstream tests. |
| 2 | `u64` bounds on major/minor/patch (X3) | Python's ints are unbounded. Propagates into `next_*`. |
| 3 | No `Ord` | `.sort()`, `.max()`, `BTreeMap` unavailable; use `sort_by`. |
| 4 | 8 Version-scoped upstream tests unsupported | reported, not faked |
| 5 | 48 upstream tests not attempted | Phase 2 or Django |
| 6 | PyO3 pinned to 0.24 | toolchain constraint on windows-gnu; relax on MSVC |
| 7 | Bridge tested on CPython 3.11 / Windows only | no other platform verified |
| 8 | `SpecItem` import stub in the shim | constants only; `__init__` raises |
| 9 | Benchmark is a microbenchmark | single-threaded wall clock, no statistics |
| 10 | Commit history groups by concern | D6 and D7 land together |

**Not a limitation but worth stating:** the corpus is committed, so `cargo test`
needs no Python. Python is required only to regenerate it or run the bridge.

---

## 7. Comparison with the original Python implementation

### Behavior

| aspect | Python | This port |
| --- | --- | --- |
| Parse rules | regex + post-validation | hand-rolled, linear, equivalent |
| Error type | bare `ValueError` | typed `ParseError` enum; bridge flattens to `ValueError` |
| Error ordering | four passes | identical ordering, asserted |
| `==` | compares build | compares build |
| `<` `<=` `>` `>=` | ignore build | ignore build |
| Total order? | no | no (`Ord` deliberately absent) |
| `prerelease` / `build` | `tuple` | `Vec<String>`; `tuple` via bridge |
| Numeric identifiers | unbounded `int` | unbounded (string comparison) |
| major/minor/patch | unbounded `int` | `u64` ← **divergence X3** |
| Non-ASCII digits | accepted | rejected ← **divergence X2** |
| Trailing newline | accepted | accepted |
| Dependencies | none | none (core) |

### Performance

**Method.** 7 whole-process runs of each implementation, same 10 inputs, same
machine. Figures are **medians**; ratios are rounded to one significant figure
because the underlying measurements are noisy.

- Rust: `cargo run --release --example bench` — 20,000 iterations × 10 inputs per operation
- Python: `timeit` on upstream `base.py` — 2,000 iterations × 10 inputs per operation
- Environment: Intel i5-6200U (2C/4T, mobile), Windows 11, balanced power plan,
  rustc 1.97.1 `x86_64-pc-windows-gnu`, CPython 3.11.9

| operation | Python (median) | Rust (median) | ratio |
| --- | --- | --- | --- |
| parse | 11,900 ns | 825 ns | ~14× |
| `str()` / `Display` | 1,580 ns | 594 ns | ~3× |
| `<` (precedence) | 190 ns | 3.7 ns | ~50× |
| `==` | 302 ns | 3.5 ns | ~90× |
| `next_major()` | 4,830 ns | 4.9 ns | ~1000× |
| `truncate()` | 4,660 ns | 13.5 ns | ~350× |
| parse → `str()` | 14,600 ns | 1,630 ns | ~9× |

**Confidence: low on absolute numbers, high on orders of magnitude.**

The development machine is a 2-core mobile CPU with frequency scaling, and it is
not suitable for precise benchmarking. Across the 7 runs, spread
(`(max−min)/median`) reached **19%–298%** on the Rust side and **61%–289%** on
the Python side. Individual figures should not be quoted to two significant
figures; the ratios are stable only as orders of magnitude.

Two further caveats:

- The large `next_major` and `truncate` ratios are partly an artifact — Python
  rebuilds a `Version` through its validating constructor
  (`base.py:133` → `_validate_kwargs`), while Rust constructs a struct directly.
- Parse and comparison are the representative operations.

A defensible summary: **parsing is roughly an order of magnitude faster,
comparison roughly two, and operations that rebuild a `Version` roughly three.**

---

## 8. Future work roadmap

| phase | work | unlocks | est. |
| --- | --- | --- | --- |
| **1a** | `partial=True` — `partial_version_re`, `None` components, the alternate `__str__` branch | **4** upstream tests | ~4 h |
| **1b** | Kwargs constructor + `_validate_kwargs` | **1** upstream test | ~2 h |
| **1c** | `precedence_key`, done honestly (port `MaxIdentifier` / `NumericIdentifier` / `AlphaIdentifier`) | **1** upstream test | ~3 h |
| **1d** | `__iter__`, `coerce()`, subclass construction | 1 test + API parity | ~3 h |
| **2a** | `Range` + `SpecItem` core matching | foundation for all Spec work | ~8 h |
| **2b** | `SimpleSpec` parser and clause algebra (`AnyOf`/`AllOf`) | **~20** upstream tests | ~12 h |
| **2c** | `NpmSpec` | **~2** upstream tests | ~6 h |
| **3** | Publish to crates.io + PyPI wheels via maturin/CI | distribution | ~4 h |
| — | Django fields | 16 tests | out of scope |

### Recommended order and why

1. **1a (`partial=True`)** — best tests-per-hour, but it touches core parsing, so
   do it while the differential harness is fresh.
2. **2a → 2b** — Spec is the bulk of the remaining suite; `Range` must land first.
3. **1c** only if `precedence_key` is genuinely needed — otherwise
   `cmp_with_build` already covers the use case.

### Carrying the method forward

The differential harness generalises: `gen_corpus.py` can record `Spec.match()`
results the same way it records parsing. Any Phase 2 work should extend the
corpus **before** implementing, so the oracle exists first.
