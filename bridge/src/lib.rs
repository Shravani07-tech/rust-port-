//! PyO3 bridge exposing the Phase 1 `Version` API to Python.
//!
//! This is a pure translation layer. It contains no version logic of its own —
//! every behavior comes from the `semantic_version` crate — so the core stays
//! independently testable and unaware that a bridge exists.
//!
//! Scope is exactly the currently-implemented API. Anything not implemented
//! raises `NotImplementedError` with a pointer to the reason, rather than
//! silently approximating upstream. See BRIDGE.md.

use pyo3::basic::CompareOp;
use pyo3::exceptions::{PyNotImplementedError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyString, PyTuple};

use semantic_version::{TruncateLevel, Version as CoreVersion};

/// Upstream raises a bare `ValueError` for every parse failure, so the bridge
/// flattens the port's typed error back to that, preserving the message text.
fn to_value_err(e: semantic_version::ParseError) -> PyErr {
    PyValueError::new_err(e.to_string())
}

#[pyclass(name = "Version", module = "semantic_version")]
#[derive(Clone)]
pub struct PyVersion {
    inner: CoreVersion,
}

#[pymethods]
impl PyVersion {
    /// `Version(version_string)`.
    ///
    /// `Version(None)` raises `ValueError` with upstream's message, which is
    /// what `ParsingTestCase.invalids` expects for its `None` entry.
    ///
    /// The keyword form `Version(major=1, minor=2, ...)` is **not implemented**;
    /// passing any of those raises `NotImplementedError` rather than guessing.
    #[new]
    #[pyo3(signature = (version_string=None, major=None, minor=None, patch=None, prerelease=None, build=None, partial=false))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        version_string: Option<&str>,
        major: Option<PyObject>,
        minor: Option<PyObject>,
        patch: Option<PyObject>,
        prerelease: Option<PyObject>,
        build: Option<PyObject>,
        partial: bool,
    ) -> PyResult<Self> {
        if partial {
            return Err(PyNotImplementedError::new_err(
                "partial=True is not implemented in this port (Phase 1 scope); \
                 see BRIDGE.md",
            ));
        }
        if major.is_some()
            || minor.is_some()
            || patch.is_some()
            || prerelease.is_some()
            || build.is_some()
        {
            return Err(PyNotImplementedError::new_err(
                "the keyword constructor Version(major=..., ...) is not implemented \
                 in this port (Phase 1 scope); see BRIDGE.md",
            ));
        }
        match version_string {
            // Matches base.py's "Call either Version('1.2.3') or Version(major=1, ...)"
            None => Err(PyValueError::new_err(
                "Call either Version('1.2.3') or Version(major=1, ...).",
            )),
            Some(s) => Ok(PyVersion {
                inner: CoreVersion::parse(s).map_err(to_value_err)?,
            }),
        }
    }

    #[getter]
    fn major(&self) -> u64 {
        self.inner.major
    }

    #[getter]
    fn minor(&self) -> u64 {
        self.inner.minor
    }

    #[getter]
    fn patch(&self) -> u64 {
        self.inner.patch
    }

    /// Upstream stores identifiers as a **tuple**, and
    /// `VersionTestCase.test_parsing` compares against tuple literals, so a
    /// list would fail even though the contents match.
    #[getter]
    fn prerelease<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.inner.prerelease.iter().map(|s| s.as_str()))
    }

    #[getter]
    fn build<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.inner.build.iter().map(|s| s.as_str()))
    }

    fn __str__(&self) -> String {
        self.inner.to_string()
    }

    /// `base.py:412-417` formats as `Version('1.2.3')`; `test_str` asserts it.
    fn __repr__(&self) -> String {
        format!("Version('{}')", self.inner)
    }

    fn __hash__(&self) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut h = DefaultHasher::new();
        self.inner.hash(&mut h);
        h.finish()
    }

    /// Reproduces upstream's split behavior exactly: `__eq__` compares build,
    /// while the ordering operators ignore it. Returning `NotImplemented` for a
    /// non-`Version` operand is what makes `v < '0.1.0'` raise `TypeError` and
    /// `v == '0.1.0'` evaluate to `False`, as `test_invalid_comparisons` and
    /// `test_compare_to_self` require.
    fn __richcmp__(
        &self,
        other: &Bound<'_, PyAny>,
        op: CompareOp,
        py: Python<'_>,
    ) -> PyResult<PyObject> {
        let Ok(other) = other.extract::<PyRef<PyVersion>>() else {
            return Ok(py.NotImplemented());
        };
        let result = match op {
            CompareOp::Eq => self.inner == other.inner,
            CompareOp::Ne => self.inner != other.inner,
            CompareOp::Lt => self.inner < other.inner,
            CompareOp::Le => self.inner <= other.inner,
            CompareOp::Gt => self.inner > other.inner,
            CompareOp::Ge => self.inner >= other.inner,
        };
        Ok(result.into_pyobject(py)?.to_owned().into_any().unbind())
    }

    fn next_major(&self) -> PyVersion {
        PyVersion {
            inner: self.inner.next_major(),
        }
    }

    fn next_minor(&self) -> PyVersion {
        PyVersion {
            inner: self.inner.next_minor(),
        }
    }

    fn next_patch(&self) -> PyVersion {
        PyVersion {
            inner: self.inner.next_patch(),
        }
    }

    /// Upstream takes the level as a string and defaults to `"patch"`; the core
    /// crate uses an enum, so the mapping happens here. An unknown level raises
    /// `ValueError` with upstream's message (`base.py:222`).
    #[pyo3(signature = (level="patch"))]
    fn truncate(&self, level: &str) -> PyResult<PyVersion> {
        let level = match level {
            "build" => TruncateLevel::Build,
            "prerelease" => TruncateLevel::Prerelease,
            "patch" => TruncateLevel::Patch,
            "minor" => TruncateLevel::Minor,
            "major" => TruncateLevel::Major,
            other => {
                return Err(PyValueError::new_err(format!(
                    "Invalid truncation level `{}`.",
                    other
                )))
            }
        };
        Ok(PyVersion {
            inner: self.inner.truncate(level),
        })
    }
}

/// `base.compare(v1, v2)` — `base.py:602-603`, which delegates to `__cmp__`.
///
/// Returns `NotImplemented` when the two are neither `<`, `>`, nor `==`, which
/// happens exactly when they differ only in build metadata.
/// `TopLevelTestCase.test_compare` asserts that case explicitly.
#[pyfunction]
fn compare(py: Python<'_>, v1: &str, v2: &str) -> PyResult<PyObject> {
    let a = CoreVersion::parse(v1).map_err(to_value_err)?;
    let b = CoreVersion::parse(v2).map_err(to_value_err)?;

    let result: i32 = if a < b {
        -1
    } else if a > b {
        1
    } else if a == b {
        0
    } else {
        return Ok(py.NotImplemented());
    };
    Ok(result.into_pyobject(py)?.into_any().unbind())
}

/// `base.validate(version_string)` — `base.py:610-616`.
#[pyfunction]
fn validate(version_string: &str) -> bool {
    CoreVersion::parse(version_string).is_ok()
}

/// Anything in upstream's public surface that this port does not implement.
/// Calling one raises `NotImplementedError` rather than failing obscurely, so a
/// test that needs it reports the reason instead of a confusing AttributeError.
#[pyfunction]
#[pyo3(signature = (*_args, **_kwargs))]
fn _unimplemented(_args: &Bound<'_, PyTuple>, _kwargs: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
    Err(PyNotImplementedError::new_err(
        "not implemented in this port: Spec/SimpleSpec/NpmSpec/SpecItem/Range/coerce \
         are Phase 2, and partial=True is out of Phase 1 scope. See BRIDGE.md",
    ))
}

#[pymodule]
fn _semver_rs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyVersion>()?;
    m.add_function(wrap_pyfunction!(compare, m)?)?;
    m.add_function(wrap_pyfunction!(validate, m)?)?;
    m.add_function(wrap_pyfunction!(_unimplemented, m)?)?;
    m.add("__doc__", PyString::new(m.py(), "Rust-backed semantic_version"))?;
    Ok(())
}
