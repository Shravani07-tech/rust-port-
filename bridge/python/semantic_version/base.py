"""Mirrors upstream's `semantic_version.base` module surface.

`tests/test_base.py` does `from semantic_version import base` and then reaches
for `base.Version`, `base.compare`, and `base.validate`. Those three are backed
by the Rust implementation; everything else upstream exposes here is Phase 2 and
absent by design.
"""

from _semver_rs import Version, compare, validate


class SpecItem(object):
    """NON-FUNCTIONAL STUB. Not an implementation of SpecItem.

    `test_base.py`'s `SpecItemTestCase` class *body* evaluates
    `base.SpecItem.KIND_EQUAL` and friends at import time, so without these
    constants the whole module fails to import and every Version-scoped test in
    it becomes unrunnable — including the 10 that do pass.

    This exposes the constants (copied verbatim from base.py:517-528) and
    nothing else. Constructing or using it raises, so no SpecItem test can pass
    by accident. Spec matching is Phase 2 and deliberately unimplemented.
    """

    KIND_ANY = '*'
    KIND_LT = '<'
    KIND_LTE = '<='
    KIND_EQUAL = '=='
    KIND_SHORTEQ = '='
    KIND_EMPTY = ''
    KIND_GTE = '>='
    KIND_GT = '>'
    KIND_NEQ = '!='
    KIND_CARET = '^'
    KIND_TILDE = '~'
    KIND_COMPATIBLE = '~='

    def __init__(self, *args, **kwargs):
        raise NotImplementedError(
            "SpecItem is not implemented in this port (Phase 2). Only its "
            "KIND_* constants exist, so that test_base.py can be imported."
        )


__all__ = ["Version", "compare", "validate", "SpecItem"]
