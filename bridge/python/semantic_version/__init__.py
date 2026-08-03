"""Rust-backed drop-in for the parts of `semantic_version` this port implements.

Deliberately thin: it re-exports the compiled extension so that upstream's
`import semantic_version` and `from semantic_version import base` both resolve
without any change to the original test files.

Only the Phase 1 Version API is available. Spec/SimpleSpec/NpmSpec/SpecItem/
Range/coerce and partial=True are not implemented; see BRIDGE.md.
"""

from _semver_rs import Version, compare, validate

from . import base

__all__ = ["Version", "compare", "validate", "base"]
