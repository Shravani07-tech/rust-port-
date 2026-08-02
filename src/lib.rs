//! Rust port of `python-semanticversion` (rbarrois/python-semanticversion).
//!
//! Phase 1 scope: the core `Version` type only — parsing, display, and
//! SemVer 2.0.0 precedence. No spec/range matching, no Python bridge.

pub mod version;

pub use version::{Field, ParseError, Section, TruncateLevel, Version};
