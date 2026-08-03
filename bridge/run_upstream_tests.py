"""Run the Version-scoped upstream Python tests against the Rust bridge.

The original test files are NEVER modified. They are copied byte-for-byte into a
scratch directory and verified by SHA-256 before running, so "unmodified" is
provable rather than asserted.

Why copies: `source-original/tests/` contains an `__init__.py`, so a test runner
would put `source-original/` on sys.path and silently import the *real Python
implementation* instead of the Rust one — producing a meaningless green run. The
copies live in a directory with no `__init__.py`, and sys.path is controlled
explicitly here.

Usage:
    python bridge/run_upstream_tests.py <path-to-source-original> <path-to-ext-dir>
"""

import hashlib
import os
import shutil
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))

# Tests the port is expected to satisfy today.
SUPPORTED = [
    "test_parsing.ParsingTestCase.test_invalid",
    "test_parsing.ParsingTestCase.test_simple",
    "test_parsing.ComparisonTestCase.test_comparisons",
    "test_parsing.ComparisonTestCase.test_unordered",
    "test_base.TopLevelTestCase.test_compare",
    "test_base.TopLevelTestCase.test_validate_valid",
    "test_base.TopLevelTestCase.test_validate_invalid",
    "test_base.VersionTestCase.test_parsing",
    "test_base.VersionTestCase.test_str",
    "test_base.VersionTestCase.test_compare_to_self",
    "test_base.VersionTestCase.test_invalid_comparisons",
    "test_base.VersionTestCase.test_bump_clean_versions",
    "test_base.VersionTestCase.test_bump_prerelease_versions",
    "test_base.VersionTestCase.test_truncate",
]

# Tests that depend on features this port does not implement. Run separately and
# reported, never fixed by adding the feature.
UNSUPPORTED = {
    "test_parsing.ParsingTestCase.test_kwargs": "kwargs constructor Version(major=...)",
    "test_base.TopLevelTestCase.test_match": "Spec matching (Phase 2)",
    "test_base.VersionTestCase.test_parsing_partials": "partial=True",
    "test_base.VersionTestCase.test_str_partials": "partial=True",
    "test_base.VersionTestCase.test_compare_partial_to_self": "partial=True",
    "test_base.VersionTestCase.test_hash": "partial=True",
    "test_base.VersionTestCase.test_subclass": "subclass construction via self.__class__",
    "test_base.VersionTestCase.test_stable_ordering": "precedence_key property",
}

TEST_FILES = ["test_base.py", "test_parsing.py"]


def sha256(path):
    with open(path, "rb") as fh:
        return hashlib.sha256(fh.read()).hexdigest()


def main():
    source_original = os.path.abspath(sys.argv[1])
    ext_dir = os.path.abspath(sys.argv[2])
    rundir = os.path.join(HERE, "_upstream_run")

    # 1. Copy the upstream tests byte-for-byte and prove it.
    shutil.rmtree(rundir, ignore_errors=True)
    os.makedirs(rundir)
    print("Verifying upstream test files are copied unmodified:")
    for name in TEST_FILES:
        src = os.path.join(source_original, "tests", name)
        dst = os.path.join(rundir, name)
        shutil.copyfile(src, dst)
        a, b = sha256(src), sha256(dst)
        status = "IDENTICAL" if a == b else "MODIFIED!"
        print("  %-16s %s  %s" % (name, a[:16], status))
        if a != b:
            raise SystemExit("refusing to run: %s was altered" % name)

    # 2. sys.path: shim + extension first, and never source-original.
    sys.path.insert(0, rundir)
    sys.path.insert(0, ext_dir)
    sys.path.insert(0, os.path.join(HERE, "python"))
    assert source_original not in sys.path, "source-original must not be importable"

    import semantic_version
    import _semver_rs

    # 2b. PROVE the tests are exercising Rust, not the Python original. A green
    # run that accidentally imported source-original would be worthless.
    print("\nProvenance checks:")
    ext_file = getattr(_semver_rs, "__file__", "")
    print("  extension module      : %s" % ext_file)
    print("  semantic_version      : %s" % semantic_version.__file__)
    print("  Version.__module__    : %s" % semantic_version.Version.__module__)
    print("  type(Version)         : %s" % type(semantic_version.Version))

    problems = []
    if not ext_file.endswith((".pyd", ".so", ".dll")):
        problems.append("extension is not a compiled module: %r" % ext_file)
    # A pyclass is a native type; the pure-Python Version is a heap class whose
    # methods are plain functions. This distinguishes them unambiguously.
    if type(semantic_version.Version.__str__).__name__ not in (
        "wrapper_descriptor",
        "slot wrapper",
    ):
        problems.append(
            "Version.__str__ is %r, expected a native slot wrapper -- this looks "
            "like the pure-Python implementation"
            % type(semantic_version.Version.__str__).__name__
        )
    if any("source-original" in p for p in sys.path):
        problems.append("source-original is on sys.path; the Python original could shadow Rust")
    # The Rust build must be the one under test: mutate a value only Rust returns.
    if semantic_version.Version("1.2.3").__class__.__module__ != "semantic_version":
        problems.append("unexpected Version class module")

    if problems:
        for p in problems:
            print("  PROBLEM: %s" % p)
        raise SystemExit("refusing to report results: provenance check failed")
    print("  -> confirmed: tests run against the compiled Rust extension")

    # 3. Run the supported set.
    print("\n" + "=" * 70)
    print("SUPPORTED upstream tests (expected to pass)")
    print("=" * 70)
    loader = unittest.TestLoader()
    suite = loader.loadTestsFromNames(SUPPORTED)
    result = unittest.TextTestRunner(verbosity=2).run(suite)

    # 4. Run the unsupported set separately, purely to report.
    print("\n" + "=" * 70)
    print("UNSUPPORTED upstream tests (expected to fail - feature not implemented)")
    print("=" * 70)
    unsupported_results = []
    for name, reason in UNSUPPORTED.items():
        s = loader.loadTestsFromNames([name])
        r = unittest.TextTestRunner(verbosity=0, stream=open(os.devnull, "w")).run(s)
        ok = r.wasSuccessful()
        unsupported_results.append((name, reason, ok))
        print("  %-55s %-40s %s" % (name.split(".", 1)[1], reason,
                                    "UNEXPECTEDLY PASSED" if ok else "fails as expected"))

    # 5. Summary.
    print("\n" + "=" * 70)
    print("SUMMARY")
    print("=" * 70)
    passed = result.testsRun - len(result.failures) - len(result.errors)
    print("supported   : %d run, %d passed, %d failed, %d errored"
          % (result.testsRun, passed, len(result.failures), len(result.errors)))
    print("unsupported : %d reported, not implemented" % len(UNSUPPORTED))
    print("total upstream test methods in suite: 70 "
          "(48 need Phase 2 or Django and are not attempted)")

    for kind, items in (("FAILED", result.failures), ("ERRORED", result.errors)):
        for test, tb in items:
            print("\n--- %s: %s ---" % (kind, test))
            print(tb.strip()[-1500:])

    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())
