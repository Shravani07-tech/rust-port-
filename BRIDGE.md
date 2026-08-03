# Python bridge

A minimal PyO3 bridge that makes the Rust `Version` importable from Python, so
the **original, unmodified** upstream test suite can be executed against it.

**Result: 14 of the 22 Version-scoped upstream tests pass. 8 are reported as
unsupported rather than made to pass.**

## Run it

```powershell
.\bridge\build_and_test.ps1
```

Builds the extension, stages it as a `.pyd`, and runs the upstream tests.
Requires Rust stable, Python 3, and `../source-original`.

## Design

Three pieces, deliberately small:

| piece | role |
| --- | --- |
| `bridge/src/lib.rs` | PyO3 translation layer. **No version logic** — every behavior comes from the core crate. |
| `bridge/python/semantic_version/` | ~40-line pure-Python shim so `import semantic_version` and `from semantic_version import base` both resolve. |
| `bridge/run_upstream_tests.py` | Copies the upstream tests byte-for-byte, proves it by SHA-256, and runs them. |

### Isolation

The bridge is a **separate crate with its own workspace root**. The core crate's
`Cargo.toml` and `src/` are untouched — verifiable with:

```sh
git diff --stat HEAD -- src/ Cargo.toml    # empty
```

The core suite (30 tests) still passes independently and has no knowledge that a
bridge exists.

## Two build obstacles worth recording

### 1. PyO3 must be pinned to 0.24 on this host

The Rust host here is `x86_64-pc-windows-gnu` (MSVC was unavailable when the
toolchain was installed). PyO3 **0.25+** links CPython through rustc's
`raw-dylib`, which on windows-gnu requires GNU `dlltool` **and** an assembler.
rustup ships `dlltool.exe` in its self-contained directory but **no `as.exe`**,
so dlltool fails with a bare `CreateProcess` error. pyo3-ffi 0.29 hard-codes the
raw-dylib path on Windows with no opt-out:

```rust
// pyo3-ffi-0.29.1/build.rs
if target_os == "windows" {
    println!("cargo:rustc-cfg=pyo3_dll=\"{lib_name}\"");   // raw-dylib, no escape hatch
}
```

PyO3 **0.24** instead links against Python's own import library
(`<prefix>/libs/python311.lib`), which needs neither dlltool nor an assembler.
That works, and a MinGW-produced `cdylib` loads cleanly into MSVC-built
CPython 3.11.

If you build on an MSVC host, newer PyO3 should work and the pin can be relaxed.

### 2. maturin is not required

The extension is a plain `cdylib`. Python loads it once renamed `.dll` → `.pyd`,
which is what `build_and_test.ps1` does. Skipping maturin removes a dependency
and a failure mode; nothing is lost, since no wheel needs to be published.

## Running the upstream tests honestly

Two traps, both defended against in `run_upstream_tests.py`:

**The tests are never modified.** They are copied into a scratch directory and
each copy is SHA-256-compared against the original before anything runs. A
mismatch aborts.

**`source-original/tests/` contains an `__init__.py`.** A normal test-runner
invocation would therefore put `source-original/` on `sys.path` and silently
import the *real Python implementation* — producing a green run that proves
nothing. The copies live in a directory with no `__init__.py`, and `sys.path` is
constructed explicitly.

The runner then **proves** it is exercising Rust before reporting results:

- the extension's `__file__` ends in `.pyd`
- `Version.__str__` is a native `wrapper_descriptor`, not a Python function
- `source-original` is not on `sys.path`

If any check fails it refuses to report.

## Results

```
supported   : 14 run, 14 passed, 0 failed, 0 errored
unsupported : 8 reported, not implemented
```

### Passing (14)

| test | notes |
| --- | --- |
| `ParsingTestCase.test_invalid` | includes `Version(None)` → `ValueError` |
| `ParsingTestCase.test_simple` | |
| `ComparisonTestCase.test_comparisons` | needs module-level `compare()` |
| `ComparisonTestCase.test_unordered` | the build-metadata operator matrix (D6) |
| `TopLevelTestCase.test_compare` | `compare()` returns the real `NotImplemented` singleton |
| `TopLevelTestCase.test_validate_valid` | |
| `TopLevelTestCase.test_validate_invalid` | |
| `VersionTestCase.test_parsing` | `prerelease`/`build` exposed as **tuples**, not lists |
| `VersionTestCase.test_str` | needs `__repr__` → `Version('1.2.3')` |
| `VersionTestCase.test_compare_to_self` | |
| `VersionTestCase.test_invalid_comparisons` | `__richcmp__` returns `NotImplemented` → `TypeError` |
| `VersionTestCase.test_bump_clean_versions` | |
| `VersionTestCase.test_bump_prerelease_versions` | |
| `VersionTestCase.test_truncate` | bridge maps the string level onto `TruncateLevel` |

### Not supported — reported, not fixed (8)

| test | blocked on |
| --- | --- |
| `ParsingTestCase.test_kwargs` | keyword constructor `Version(major=…)` |
| `TopLevelTestCase.test_match` | Spec matching (Phase 2) |
| `VersionTestCase.test_parsing_partials` | `partial=True` |
| `VersionTestCase.test_str_partials` | `partial=True` |
| `VersionTestCase.test_compare_partial_to_self` | `partial=True` |
| `VersionTestCase.test_hash` | `partial=True` |
| `VersionTestCase.test_subclass` | construction via `self.__class__` |
| `VersionTestCase.test_stable_ordering` | `precedence_key` property |

Calling an unimplemented path raises `NotImplementedError` with the reason,
rather than approximating upstream and passing for the wrong reason.

On `test_stable_ordering` specifically: it only asserts that two permutations
sort identically, so *any* consistent key would make it pass without actually
reproducing `precedence_key`'s semantics. That would be a green light earned
dishonestly, so it is left unsupported.

### The one concession: a `SpecItem` stub

`test_base.py`'s `SpecItemTestCase` **class body** evaluates
`base.SpecItem.KIND_EQUAL` at import time. Without that attribute the entire
module fails to import and all 10 of its Version-scoped tests become unrunnable.

`bridge/python/semantic_version/base.py` therefore defines a `SpecItem` carrying
only the `KIND_*` string constants, copied verbatim from `base.py:517-528`. Its
`__init__` raises `NotImplementedError`, so no SpecItem test can pass by
accident. This is an import shim, not an implementation — Spec remains Phase 2
and unimplemented.

## Scope of the remaining 48 tests

Of 70 upstream test methods, 22 are Version-scoped (14 passing, 8 unsupported).
The other 48 need `Spec`/`SimpleSpec`/`NpmSpec`/`SpecItem`/`Range`/`coerce`
(Phase 2) or Django, and are not attempted.
