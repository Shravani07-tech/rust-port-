//! The core `Version` type.
//!
//! Parsing mirrors `semantic_version/base.py`'s `Version.parse` / `Version.__init__`
//! for the non-partial case (`partial=True` is deprecated upstream and out of Phase 1
//! scope). Ordering implements SemVer 2.0.0 §11 precedence.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

/// A parsed SemVer 2.0.0 version.
///
/// `prerelease` and `build` hold the dot-separated identifiers already split
/// apart, matching the Python type's tuple fields. Empty vectors mean "absent";
/// the Python code uses `()` for the same thing in non-partial mode.
///
/// `PartialEq`/`Eq`/`Hash` are derived, which compares and hashes every field
/// including `build` — exactly what `Version.__eq__` and `Version.__hash__` do
/// upstream. Ordering deliberately ignores `build`; see [`Version::precedence_cmp`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub prerelease: Vec<String>,
    pub build: Vec<String>,
}

/// Which numeric core component a parse error refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Major,
    Minor,
    Patch,
}

impl Field {
    fn name(self) -> &'static str {
        match self {
            Field::Major => "major",
            Field::Minor => "minor",
            Field::Patch => "patch",
        }
    }
}

/// Truncation level for [`Version::truncate`].
///
/// Upstream takes a string and raises `ValueError` for anything unrecognised
/// (`base.py:222`). An enum makes that error unrepresentable, so there is no
/// runtime failure to reproduce; the accepted levels are otherwise identical.
/// `Patch` is upstream's default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TruncateLevel {
    /// Keep everything, including build metadata. Returns a copy.
    Build,
    /// Keep the prerelease, drop build metadata.
    Prerelease,
    /// Keep major/minor/patch, drop prerelease and build. Upstream's default.
    #[default]
    Patch,
    /// Keep major/minor, zero the patch.
    Minor,
    /// Keep major, zero minor and patch.
    Major,
}

/// Which dot-separated section a parse error refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Prerelease,
    Build,
}

impl Section {
    fn name(self) -> &'static str {
        match self {
            Section::Prerelease => "prerelease",
            Section::Build => "build",
        }
    }
}

/// Everything `Version.parse` raises as `ValueError`, kept as distinct variants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// `Invalid empty version string`
    Empty,
    /// The string does not match `^(\d+)\.(\d+)\.(\d+)(?:-([0-9a-zA-Z.-]+))?(?:\+([0-9a-zA-Z.-]+))?$`
    InvalidVersionString(String),
    /// `Invalid leading zero in <field>` — e.g. `01.2.3`
    LeadingZero { field: Field, input: String },
    /// `Invalid empty identifier` — e.g. `1.2.3-alpha..1`
    EmptyIdentifier { section: Section, joined: String },
    /// `Invalid leading zero in identifier` — e.g. `1.2.3-alpha.01` (prerelease only)
    LeadingZeroIdentifier { identifier: String },
    /// No Python equivalent: `major`/`minor`/`patch` do not fit in `u64`.
    /// Python's ints are unbounded; see the "Divergences" note in the crate docs.
    NumericOverflow { field: Field, value: String },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Empty => write!(f, "Invalid empty version string"),
            ParseError::InvalidVersionString(s) => write!(f, "Invalid version string: {:?}", s),
            ParseError::LeadingZero { field, input } => {
                write!(f, "Invalid leading zero in {}: {:?}", field.name(), input)
            }
            ParseError::EmptyIdentifier { section, joined } => write!(
                f,
                "Invalid empty identifier in {} {:?}",
                section.name(),
                joined
            ),
            ParseError::LeadingZeroIdentifier { identifier } => {
                write!(f, "Invalid leading zero in identifier {:?}", identifier)
            }
            ParseError::NumericOverflow { field, value } => write!(
                f,
                "Numeric component {} does not fit in u64: {:?}",
                field.name(),
                value
            ),
        }
    }
}

impl std::error::Error for ParseError {}

// --- small helpers, each mirroring one line of base.py -----------------------

/// `str.isdigit()` restricted to ASCII (see divergence note on Unicode digits).
fn is_numeric(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `base.py::_has_leading_zero`: non-empty, starts with '0', all digits, not just "0".
fn has_leading_zero(s: &str) -> bool {
    is_numeric(s) && s.len() > 1 && s.starts_with('0')
}

/// The regex character class `[0-9a-zA-Z.-]` used for both prerelease and build.
fn is_identifier_charset(s: &str) -> bool {
    s.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

/// `"007" -> "7"`, `"000" -> "0"`. Matches Python's `int()` normalisation without
/// bounding the value to `u64`.
fn strip_leading_zeros(s: &str) -> &str {
    let trimmed = s.trim_start_matches('0');
    if trimmed.is_empty() {
        "0"
    } else {
        trimmed
    }
}

// --- parsing -----------------------------------------------------------------

impl Version {
    /// Convenience constructor for a plain `major.minor.patch`.
    pub fn new(major: u64, minor: u64, patch: u64) -> Self {
        Version {
            major,
            minor,
            patch,
            prerelease: Vec::new(),
            build: Vec::new(),
        }
    }

    /// Named alias for [`FromStr`], mirroring Python's `Version.parse`.
    pub fn parse(s: &str) -> Result<Version, ParseError> {
        <Version as FromStr>::from_str(s)
    }

    /// Python's `Version._validate_identifiers`.
    ///
    /// Both checks run per identifier, in order, so an input with several
    /// problems reports the same one Python's loop would report first.
    fn validate_identifiers(
        raw: &str,
        section: Section,
        allow_leading_zeroes: bool,
    ) -> Result<Vec<String>, ParseError> {
        let items: Vec<&str> = raw.split('.').collect();
        for item in &items {
            if item.is_empty() {
                return Err(ParseError::EmptyIdentifier {
                    section,
                    joined: raw.to_string(),
                });
            }
            if !allow_leading_zeroes && has_leading_zero(item) {
                return Err(ParseError::LeadingZeroIdentifier {
                    identifier: (*item).to_string(),
                });
            }
        }
        Ok(items.into_iter().map(str::to_string).collect())
    }
}

impl FromStr for Version {
    type Err = ParseError;

    /// Reproduces `Version.parse(version_string, partial=False)`.
    ///
    /// The upstream regex is
    /// `^(\d+)\.(\d+)\.(\d+)(?:-([0-9a-zA-Z.-]+))?(?:\+([0-9a-zA-Z.-]+))?$`.
    /// It is hand-rolled here rather than pulled in as a dependency, which is
    /// sound because the three sections are separated by characters that cannot
    /// appear in the sections to their left: the numeric core is digits and dots
    /// only, and neither the core nor the prerelease may contain `+`. So the
    /// first `+` always starts build metadata, and the first `-` in what remains
    /// always starts the prerelease — no backtracking is possible.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.is_empty() {
            return Err(ParseError::Empty);
        }
        let invalid = || ParseError::InvalidVersionString(s.to_string());

        // Python's `$` (without re.MULTILINE) matches at end of string *or*
        // immediately before a single trailing newline, so upstream accepts
        // "1.2.3\n" as 1.2.3. Verified against base.py: exactly one '\n', and
        // only as the final character -- "1.2.3\n\n", "1.2.3\r\n", "\n1.2.3"
        // and "1.2.3\nx" are all rejected. Error payloads keep the original
        // string, matching upstream's `%r % version_string`.
        let matched = s.strip_suffix('\n').unwrap_or(s);

        // 1. Structural split (the regex's job).
        let (rest, build_raw) = match matched.find('+') {
            Some(i) => (&matched[..i], Some(&matched[i + 1..])),
            None => (matched, None),
        };
        let (core, prerelease_raw) = match rest.find('-') {
            Some(i) => (&rest[..i], Some(&rest[i + 1..])),
            None => (rest, None),
        };

        let core_parts: Vec<&str> = core.split('.').collect();
        if core_parts.len() != 3 || !core_parts.iter().all(|p| is_numeric(p)) {
            return Err(invalid());
        }
        // The `+` quantifier on both optional groups: `1.2.3-` and `1.2.3+` are
        // rejected outright, and a second `+` lands in a section that forbids it.
        for section in [prerelease_raw, build_raw].into_iter().flatten() {
            if section.is_empty() || !is_identifier_charset(section) {
                return Err(invalid());
            }
        }

        // 2. Leading-zero checks on the core, in Python's order: major, minor, patch.
        for (field, raw) in [
            (Field::Major, core_parts[0]),
            (Field::Minor, core_parts[1]),
            (Field::Patch, core_parts[2]),
        ] {
            if has_leading_zero(raw) {
                return Err(ParseError::LeadingZero {
                    field,
                    input: s.to_string(),
                });
            }
        }

        // 3. Numeric conversion. Python's `int()` cannot fail here; `u64` can.
        let mut numbers = [0u64; 3];
        for (slot, (field, raw)) in numbers.iter_mut().zip([
            (Field::Major, core_parts[0]),
            (Field::Minor, core_parts[1]),
            (Field::Patch, core_parts[2]),
        ]) {
            *slot = raw
                .parse::<u64>()
                .map_err(|_| ParseError::NumericOverflow {
                    field,
                    value: raw.to_string(),
                })?;
        }

        // 4. Identifier validation. Prerelease rejects leading zeroes, build allows them.
        let prerelease = match prerelease_raw {
            Some(raw) => Version::validate_identifiers(raw, Section::Prerelease, false)?,
            None => Vec::new(),
        };
        let build = match build_raw {
            Some(raw) => Version::validate_identifiers(raw, Section::Build, true)?,
            None => Vec::new(),
        };

        Ok(Version {
            major: numbers[0],
            minor: numbers[1],
            patch: numbers[2],
            prerelease,
            build,
        })
    }
}

// --- display -----------------------------------------------------------------

impl fmt::Display for Version {
    /// Mirrors `Version.__str__` for non-partial versions: the core is always
    /// three components, and a section is emitted only when it has identifiers.
    /// Because parsing rejects empty sections, this round-trips any parsed input
    /// byte for byte.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if !self.prerelease.is_empty() {
            write!(f, "-{}", self.prerelease.join("."))?;
        }
        if !self.build.is_empty() {
            write!(f, "+{}", self.build.join("."))?;
        }
        Ok(())
    }
}

// --- precedence (SemVer 2.0.0 §11) -------------------------------------------

/// §11.4.1 / §11.4.2: identifiers made only of digits compare numerically;
/// everything else compares as ASCII strings.
///
/// The numeric comparison deliberately avoids `parse::<u64>()`: identifiers are
/// unbounded in the spec (and in Python), so comparing digit-count first and
/// then lexicographically gives the same answer for any length. Leading zeroes
/// are stripped first so a hand-built `"007"` still equals `"7"`, matching
/// Python's `int()`; parsing already rejects them in the prerelease.
fn cmp_identifier(a: &str, b: &str) -> Ordering {
    match (is_numeric(a), is_numeric(b)) {
        (true, true) => {
            let (a, b) = (strip_leading_zeros(a), strip_leading_zeros(b));
            a.len().cmp(&b.len()).then_with(|| a.cmp(b))
        }
        // §11.4.3: numeric identifiers always have lower precedence than
        // alphanumeric ones, regardless of value.
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        // Rust's `str` ordering is byte-wise, and identifiers are ASCII by
        // construction, so this *is* "ASCII sort order".
        (false, false) => a.cmp(b),
    }
}

/// Field-by-field comparison of two identifier lists, with §11.4.4's tie-break:
/// when every shared field is equal, the longer list wins.
fn cmp_identifiers(a: &[String], b: &[String]) -> Ordering {
    for (x, y) in a.iter().zip(b.iter()) {
        let ord = cmp_identifier(x, y);
        if ord != Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

/// §11.3: a version *with* a prerelease has lower precedence than the same
/// version without one. This is why an absent prerelease cannot simply be
/// treated as an empty list — empty would sort *first* under §11.4.4, which is
/// backwards. Python encodes the same rule with its `MaxIdentifier` sentinel.
fn cmp_prerelease(a: &[String], b: &[String]) -> Ordering {
    match (a.is_empty(), b.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => cmp_identifiers(a, b),
    }
}

impl Version {
    /// SemVer precedence: §11.2 then §11.3/§11.4 — major, minor, patch compared
    /// numerically, then the prerelease. Build metadata is *not* consulted, per
    /// §10. This is Python's `_cmp_precedence_key` comparison, and it is what
    /// backs `<`, `<=`, `>`, `>=` here just as it does upstream.
    pub fn precedence_cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
            .then_with(|| cmp_prerelease(&self.prerelease, &other.prerelease))
    }

    /// Ordering that breaks precedence ties using build metadata, mirroring
    /// Python's `precedence_key` property — the key upstream offers for
    /// explicit use as a sort key, *not* the one behind its `<` operator.
    ///
    /// Note the asymmetry with the prerelease: an absent build sorts *first*
    /// here, because Python compares plain tuples with no `MaxIdentifier`.
    pub fn cmp_with_build(&self, other: &Self) -> Ordering {
        self.precedence_cmp(other)
            .then_with(|| cmp_identifiers(&self.build, &other.build))
    }

    /// Byte-for-byte equality of every component, build metadata included.
    ///
    /// Retained as a named alias for `==`, which now has exactly these
    /// semantics (matching `Version.__eq__`).
    pub fn identical(&self, other: &Self) -> bool {
        self == other
    }

    /// `base.py:133-147`. The next major release.
    ///
    /// A prerelease of an already-clean major (`x.0.0-pre`) bumps *to* that
    /// major rather than past it, because the prerelease is already leading up
    /// to it. Prerelease and build are always dropped.
    ///
    /// Inherits X3: `major` is `u64`, so this overflows where Python would not.
    pub fn next_major(&self) -> Version {
        if !self.prerelease.is_empty() && self.minor == 0 && self.patch == 0 {
            Version::new(self.major, 0, 0)
        } else {
            Version::new(self.major + 1, 0, 0)
        }
    }

    /// `base.py:149-163`. The next minor release.
    ///
    /// A prerelease of an already-clean minor (`x.y.0-pre`) bumps *to* that
    /// minor. Prerelease and build are always dropped.
    pub fn next_minor(&self) -> Version {
        if !self.prerelease.is_empty() && self.patch == 0 {
            Version::new(self.major, self.minor, 0)
        } else {
            Version::new(self.major, self.minor + 1, 0)
        }
    }

    /// `base.py:165-179`. The next patch release.
    ///
    /// Any prerelease bumps *to* its own patch — `1.0.1-pre` becomes `1.0.1`,
    /// not `1.0.2`. Prerelease and build are always dropped.
    pub fn next_patch(&self) -> Version {
        if !self.prerelease.is_empty() {
            Version::new(self.major, self.minor, self.patch)
        } else {
            Version::new(self.major, self.minor, self.patch + 1)
        }
    }

    /// `base.py:181-222`. A copy truncated to the given level.
    ///
    /// Upstream's default level is `patch`; use [`TruncateLevel::default()`].
    pub fn truncate(&self, level: TruncateLevel) -> Version {
        match level {
            TruncateLevel::Build => self.clone(),
            TruncateLevel::Prerelease => Version {
                major: self.major,
                minor: self.minor,
                patch: self.patch,
                prerelease: self.prerelease.clone(),
                build: Vec::new(),
            },
            TruncateLevel::Patch => Version::new(self.major, self.minor, self.patch),
            TruncateLevel::Minor => Version::new(self.major, self.minor, 0),
            TruncateLevel::Major => Version::new(self.major, 0, 0),
        }
    }
}

impl PartialOrd for Version {
    /// Returns precedence ordering, ignoring build metadata — so `<`, `<=`,
    /// `>`, `>=` behave exactly as Python's `__lt__`/`__le__`/`__gt__`/`__ge__`,
    /// which all compare `_cmp_precedence_key`.
    ///
    /// `Ord` is deliberately **not** implemented. Python's comparison operators
    /// are mutually inconsistent: for `1.0.0+a` vs `1.0.0+b`, `__eq__` is False
    /// while `__le__` and `__ge__` are both True. Reproducing that faithfully
    /// means `partial_cmp` can return `Some(Equal)` for values that are `!=`,
    /// which `Ord` forbids outright and which `PartialOrd`'s documented
    /// consistency rule also technically disallows. This is a knowing,
    /// documented deviation taken to preserve Python behavior; the practical
    /// cost is that `sort`, `max`, and `BTreeMap` are unavailable — the same
    /// constraint Python has, which is why it exposes `precedence_key`.
    /// Use [`Version::precedence_cmp`] or [`Version::cmp_with_build`] with
    /// `sort_by` instead.
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.precedence_cmp(other))
    }
}

// --- tests -------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap_or_else(|e| panic!("failed to parse {:?}: {}", s, e))
    }

    // -- parsing --------------------------------------------------------------

    #[test]
    fn parses_core_components() {
        let parsed = v("1.2.3");
        assert_eq!((parsed.major, parsed.minor, parsed.patch), (1, 2, 3));
        assert!(parsed.prerelease.is_empty());
        assert!(parsed.build.is_empty());

        let parsed = v("0.0.0");
        assert_eq!((parsed.major, parsed.minor, parsed.patch), (0, 0, 0));

        let parsed = v("10.20.30");
        assert_eq!((parsed.major, parsed.minor, parsed.patch), (10, 20, 30));
    }

    #[test]
    fn parses_prerelease_and_build_identifiers() {
        let parsed = v("1.0.0-alpha.1+build.007");
        assert_eq!(parsed.prerelease, vec!["alpha", "1"]);
        assert_eq!(parsed.build, vec!["build", "007"]);

        // A '-' inside the prerelease is an ordinary identifier character.
        assert_eq!(v("1.0.0-x-y.z").prerelease, vec!["x-y", "z"]);
        // Build only, no prerelease: the '-' belongs to the build section.
        let parsed = v("1.0.0+a-b");
        assert!(parsed.prerelease.is_empty());
        assert_eq!(parsed.build, vec!["a-b"]);
    }

    #[test]
    fn rejects_malformed_strings() {
        use ParseError::*;
        assert_eq!(Version::parse(""), Err(Empty));

        for bad in ["1", "1.2", "1.2.3.4", "1.2.x", "v1.2.3", "1.2.3 ", "1.2.-3"] {
            assert!(
                matches!(Version::parse(bad), Err(InvalidVersionString(_))),
                "expected {:?} to be rejected as malformed",
                bad
            );
        }
        // The `+` quantifier on the optional groups: an empty section is invalid.
        assert!(matches!(
            Version::parse("1.2.3-"),
            Err(InvalidVersionString(_))
        ));
        assert!(matches!(
            Version::parse("1.2.3+"),
            Err(InvalidVersionString(_))
        ));
        // '+' cannot appear inside a section, so a second one is invalid.
        assert!(matches!(
            Version::parse("1.2.3+a+b"),
            Err(InvalidVersionString(_))
        ));
        // Non-ASCII is outside the [0-9a-zA-Z.-] class.
        assert!(matches!(
            Version::parse("1.2.3-alphä"),
            Err(InvalidVersionString(_))
        ));
    }

    #[test]
    fn rejects_leading_zeroes_where_the_spec_does() {
        use ParseError::*;
        assert!(matches!(
            Version::parse("01.2.3"),
            Err(LeadingZero {
                field: Field::Major,
                ..
            })
        ));
        assert!(matches!(
            Version::parse("1.02.3"),
            Err(LeadingZero {
                field: Field::Minor,
                ..
            })
        ));
        assert!(matches!(
            Version::parse("1.2.03"),
            Err(LeadingZero {
                field: Field::Patch,
                ..
            })
        ));
        // Prerelease: numeric identifiers may not have leading zeroes...
        assert!(matches!(
            Version::parse("1.2.3-alpha.01"),
            Err(LeadingZeroIdentifier { .. })
        ));
        // ...but an identifier that merely starts with '0' is fine.
        assert_eq!(v("1.2.3-0alpha").prerelease, vec!["0alpha"]);
        assert_eq!(v("1.2.3-0").prerelease, vec!["0"]);
        // Build metadata allows leading zeroes (allow_leading_zeroes=True upstream).
        assert_eq!(v("1.2.3+01").build, vec!["01"]);
    }

    /// Python's `$` matches at end of string *or* before a single trailing
    /// newline, so `Version("1.2.3\n")` succeeds upstream and `str()` drops the
    /// newline. Only one, and only in final position.
    #[test]
    fn accepts_one_trailing_newline_like_python_regex() {
        assert_eq!(v("1.2.3\n").to_string(), "1.2.3");
        assert_eq!(v("1.2.3-alpha\n").to_string(), "1.2.3-alpha");
        assert_eq!(v("1.2.3+b\n").to_string(), "1.2.3+b");

        for bad in [
            "1.2.3\n\n",
            "1.2.3\r\n",
            "\n1.2.3",
            "1.2.3\nx",
            "\n",
            "1.2.3 \n",
        ] {
            assert!(
                matches!(
                    Version::parse(bad),
                    Err(ParseError::InvalidVersionString(_))
                ),
                "expected {:?} to be rejected",
                bad
            );
        }

        // Validation still runs on the stripped text, and the error payload
        // keeps the original string exactly as `%r % version_string` does.
        match Version::parse("01.2.3\n") {
            Err(ParseError::LeadingZero { field, input }) => {
                assert_eq!(field, Field::Major);
                assert_eq!(input, "01.2.3\n");
            }
            other => panic!("expected LeadingZero, got {:?}", other),
        }
    }

    #[test]
    fn rejects_empty_identifiers() {
        use ParseError::*;
        assert!(matches!(
            Version::parse("1.2.3-alpha..1"),
            Err(EmptyIdentifier {
                section: Section::Prerelease,
                ..
            })
        ));
        assert!(matches!(
            Version::parse("1.2.3-.alpha"),
            Err(EmptyIdentifier {
                section: Section::Prerelease,
                ..
            })
        ));
        assert!(matches!(
            Version::parse("1.2.3+build..1"),
            Err(EmptyIdentifier {
                section: Section::Build,
                ..
            })
        ));
    }

    #[test]
    fn reports_the_same_error_python_reports_first() {
        // Both a leading zero in major and an empty prerelease identifier:
        // upstream validates the core first, so that is the error we must give.
        assert!(matches!(
            Version::parse("01.2.3-a..b"),
            Err(ParseError::LeadingZero {
                field: Field::Major,
                ..
            })
        ));
        // Within one section, the per-item loop hits '01' before the empty item.
        assert!(matches!(
            Version::parse("1.2.3-01."),
            Err(ParseError::LeadingZeroIdentifier { .. })
        ));
    }

    // -- display --------------------------------------------------------------

    #[test]
    fn display_round_trips() {
        for s in [
            "0.0.0",
            "1.2.3",
            "10.20.30",
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-0.3.7",
            "1.0.0-x.7.z.92",
            "1.0.0-x-y-z.-",
            "1.0.0+build",
            "1.0.0+21AF26D3-117B344092BD",
            "1.0.0-beta+exp.sha.5114f85",
            "1.2.3+01.007",
        ] {
            assert_eq!(v(s).to_string(), s, "round-trip failed for {:?}", s);
        }
    }

    // -- precedence: examples lifted from semver.org ---------------------------

    /// semver.org §11.2: "Precedence is determined by the first difference when
    /// comparing each of these identifiers from left to right".
    #[test]
    fn precedence_core_components() {
        assert!(v("1.0.0") < v("2.0.0"));
        assert!(v("2.0.0") < v("2.1.0"));
        assert!(v("2.1.0") < v("2.1.1"));
        // Transitive, and minor/patch never outrank major.
        assert!(v("1.99.99") < v("2.0.0"));
    }

    /// semver.org §11.3: "a pre-release version has lower precedence than a
    /// normal version: 1.0.0-alpha < 1.0.0".
    #[test]
    fn precedence_prerelease_below_release() {
        assert!(v("1.0.0-alpha") < v("1.0.0"));
        assert!(v("1.0.0-rc.1") < v("1.0.0"));
        // ...but only against the *same* core version.
        assert!(v("1.0.0") < v("1.0.1-alpha"));
    }

    /// semver.org §11.4.4, the full worked chain.
    #[test]
    fn precedence_semver_org_full_chain() {
        let chain = [
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0",
        ];
        for pair in chain.windows(2) {
            let (lo, hi) = (v(pair[0]), v(pair[1]));
            assert!(lo < hi, "expected {} < {}", pair[0], pair[1]);
            assert!(hi > lo, "expected {} > {}", pair[1], pair[0]);
            assert_ne!(lo, hi);
        }
    }

    /// semver.org §11.4.1: numeric identifiers compare numerically, so
    /// `beta.11 > beta.2` even though `"11" < "2"` as text.
    #[test]
    fn precedence_numeric_identifiers_are_not_lexical() {
        assert!(v("1.0.0-beta.2") < v("1.0.0-beta.11"));
        assert!(v("1.0.0-alpha.9") < v("1.0.0-alpha.10"));
        // Large values stay numeric rather than falling back to text order.
        assert!(v("1.0.0-2") < v("1.0.0-100"));
    }

    /// semver.org §11.4.3: "Numeric identifiers always have lower precedence
    /// than non-numeric identifiers."
    #[test]
    fn precedence_numeric_below_alphanumeric() {
        assert!(v("1.0.0-alpha.1") < v("1.0.0-alpha.beta"));
        // True regardless of magnitude, and regardless of ASCII order.
        assert!(v("1.0.0-99999") < v("1.0.0-A"));
        assert!(v("1.0.0-1") < v("1.0.0-alpha"));
    }

    /// semver.org §11.4.2: alphanumeric identifiers compare in ASCII sort order,
    /// where uppercase precedes lowercase.
    #[test]
    fn precedence_alphanumeric_is_ascii_order() {
        assert!(v("1.0.0-Alpha") < v("1.0.0-alpha"));
        assert!(v("1.0.0-alpha") < v("1.0.0-beta"));
        assert!(v("1.0.0-alpha") < v("1.0.0-alpha1"));
    }

    /// semver.org §11.4.4: "A larger set of pre-release fields has a higher
    /// precedence than a smaller set, if all of the preceding identifiers are equal."
    #[test]
    fn precedence_more_fields_wins_on_a_shared_prefix() {
        assert!(v("1.0.0-alpha") < v("1.0.0-alpha.1"));
        assert!(v("1.0.0-alpha.1") < v("1.0.0-alpha.1.0"));
        // Only when the prefix matches: a difference earlier on still decides.
        assert!(v("1.0.0-beta") > v("1.0.0-alpha.1.2.3"));
    }

    /// semver.org §10: "Build metadata MUST be ignored when determining version
    /// precedence."
    /// semver.org §10: "Build metadata MUST be ignored when determining version
    /// precedence." Upstream honours this in `_cmp_precedence_key` only — its
    /// `__eq__` still compares build. This test pins that exact split.
    #[test]
    fn build_metadata_is_ignored_for_precedence() {
        assert_eq!(
            v("1.0.0+build.1").precedence_cmp(&v("1.0.0+build.2")),
            Ordering::Equal
        );
        assert_eq!(
            v("1.0.0").precedence_cmp(&v("1.0.0+anything")),
            Ordering::Equal
        );
        assert_eq!(
            v("1.0.0-alpha+a").precedence_cmp(&v("1.0.0-alpha+b")),
            Ordering::Equal
        );
        // Build never overrides a real precedence difference.
        assert!(v("1.0.0-alpha+z") < v("1.0.0+a"));
    }

    /// The full operator matrix Python produces for two versions differing only
    /// in build metadata: `==` False, `!=` True, `<` False, `>` False,
    /// `<=` True, `>=` True. Verified against `base.py` __eq__ (line 477) and
    /// __le__/__ge__ (lines 498, 508), which compare `_cmp_precedence_key`.
    // `neg_cmp_op_on_partial_ord` warns that `!(a < b)` does not imply `a >= b`
    // for a partially ordered type. That is exactly the property under test: we
    // are pinning each operator's result individually, not deriving one from
    // another, so the negated form is the correct assertion here.
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    #[test]
    fn python_operator_matrix_on_build_only_difference() {
        let a = v("1.0.0+a");
        let b = v("1.0.0+b");

        assert!(a != b, "__eq__ compares build, so these are not equal");
        assert!(!(a == b));
        assert!(!(a < b), "__lt__ ignores build, so neither side is lesser");
        assert!(!(a > b));
        assert!(a <= b, "__le__ ignores build, so this is True in Python");
        assert!(a >= b);

        // Identical build metadata is equal on every operator.
        let c = v("1.0.0+a");
        assert_eq!(a, c);
        assert!(a <= c);
        assert!(a >= c);
        assert!(a.identical(&c));
    }

    /// Python's `sorted()` uses `__lt__`, which ignores build; `precedence_key`
    /// is the opt-in key that consults it. Both are reproduced here via
    /// `sort_by`, since dropping `Ord` also drops plain `.sort()`.
    /// Mirrors `VersionTestCase.test_bump_clean_versions` (base.py tests
    /// 246-321). Upstream asserts each field explicitly rather than comparing
    /// versions, because `==` ignores neither prerelease nor build here; the
    /// same is done below so a dropped prerelease cannot hide.
    #[test]
    fn bump_clean_versions() {
        let cases = [
            ("1.0.0+build", (2, 0, 0), (1, 1, 0), (1, 0, 1)),
            ("1.1.0+build", (2, 0, 0), (1, 2, 0), (1, 1, 1)),
            ("1.0.1+build", (2, 0, 0), (1, 1, 0), (1, 0, 2)),
        ];
        for (text, major, minor, patch) in cases {
            let v = v(text);
            for (got, want, what) in [
                (v.next_major(), major, "next_major"),
                (v.next_minor(), minor, "next_minor"),
                (v.next_patch(), patch, "next_patch"),
            ] {
                assert_eq!(
                    (got.major, got.minor, got.patch),
                    want,
                    "{}.{}()",
                    text,
                    what
                );
                assert!(
                    got.prerelease.is_empty(),
                    "{}.{}() kept prerelease",
                    text,
                    what
                );
                assert!(got.build.is_empty(), "{}.{}() kept build", text, what);
            }
        }
    }

    /// Mirrors `VersionTestCase.test_bump_prerelease_versions` (base.py tests
    /// 322-397). The asymmetry is the point: a prerelease of an already-clean
    /// component bumps *to* that component rather than past it, so
    /// `1.0.0-pre.next_major()` is `1.0.0`, not `2.0.0`.
    #[test]
    fn bump_prerelease_versions() {
        let cases = [
            ("1.0.0-pre+build", (1, 0, 0), (1, 0, 0), (1, 0, 0)),
            ("1.1.0-pre+build", (2, 0, 0), (1, 1, 0), (1, 1, 0)),
            ("1.0.1-pre+build", (2, 0, 0), (1, 1, 0), (1, 0, 1)),
        ];
        for (text, major, minor, patch) in cases {
            let v = v(text);
            for (got, want, what) in [
                (v.next_major(), major, "next_major"),
                (v.next_minor(), minor, "next_minor"),
                (v.next_patch(), patch, "next_patch"),
            ] {
                assert_eq!(
                    (got.major, got.minor, got.patch),
                    want,
                    "{}.{}()",
                    text,
                    what
                );
                assert!(
                    got.prerelease.is_empty(),
                    "{}.{}() kept prerelease",
                    text,
                    what
                );
                assert!(got.build.is_empty(), "{}.{}() kept build", text, what);
            }
        }
    }

    /// Mirrors `VersionTestCase.test_truncate` (base.py tests 398-406).
    #[test]
    fn truncate_levels() {
        let v = v("3.2.1-pre+build");

        // Upstream compares with ==, which is build-sensitive here, so the
        // "build" level must reproduce every field.
        assert_eq!(v.truncate(TruncateLevel::Build), v);
        assert!(v.truncate(TruncateLevel::Build).identical(&v));

        assert!(v
            .truncate(TruncateLevel::Prerelease)
            .identical(&Version::parse("3.2.1-pre").unwrap()));
        assert!(v
            .truncate(TruncateLevel::Patch)
            .identical(&Version::parse("3.2.1").unwrap()));
        assert!(v
            .truncate(TruncateLevel::Minor)
            .identical(&Version::parse("3.2.0").unwrap()));
        assert!(v
            .truncate(TruncateLevel::Major)
            .identical(&Version::parse("3.0.0").unwrap()));

        // `v.truncate()` with no argument is `patch` upstream.
        assert_eq!(TruncateLevel::default(), TruncateLevel::Patch);
    }

    #[test]
    fn sorts_into_semver_order() {
        let mut versions: Vec<Version> = [
            "1.0.0",
            "1.0.0-rc.1",
            "0.9.9",
            "1.0.0-alpha.1",
            "1.0.1",
            "1.0.0-alpha",
        ]
        .iter()
        .map(|s| v(s))
        .collect();
        versions.sort_by(Version::precedence_cmp);

        let sorted: Vec<String> = versions.iter().map(|x| x.to_string()).collect();
        assert_eq!(
            sorted,
            vec![
                "0.9.9",
                "1.0.0-alpha",
                "1.0.0-alpha.1",
                "1.0.0-rc.1",
                "1.0.0",
                "1.0.1",
            ]
        );
    }

    /// `cmp_with_build` mirrors Python's `precedence_key`, where an absent build
    /// sorts *before* a present one — the opposite of the prerelease rule,
    /// because upstream uses a plain tuple there with no `MaxIdentifier`.
    #[test]
    fn cmp_with_build_matches_python_precedence_key() {
        assert_eq!(v("1.0.0").cmp_with_build(&v("1.0.0+1")), Ordering::Less);
        assert_eq!(v("1.0.0+1").cmp_with_build(&v("1.0.0+2")), Ordering::Less);
        assert_eq!(v("1.0.0+a").cmp_with_build(&v("1.0.0+a")), Ordering::Equal);
        // Numeric build identifiers compare numerically, as NumericIdentifier does.
        assert_eq!(v("1.0.0+2").cmp_with_build(&v("1.0.0+11")), Ordering::Less);
        // Precedence still dominates the build tie-break.
        assert_eq!(
            v("1.0.0-alpha+z").cmp_with_build(&v("1.0.0+a")),
            Ordering::Less
        );
    }

    /// `Hash` is derived alongside `PartialEq`, so both consult build metadata,
    /// matching `Version.__hash__` (base.py line 419) which hashes the build tuple.
    #[test]
    fn hash_agrees_with_eq() {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        fn h(x: &Version) -> u64 {
            let mut s = DefaultHasher::new();
            x.hash(&mut s);
            s.finish()
        }

        assert_eq!(h(&v("1.0.0+a")), h(&v("1.0.0+a")));
        assert_eq!(h(&v("1.0.0-alpha.1")), h(&v("1.0.0-alpha.1")));
        // Differing build => unequal => hashes are permitted (and expected) to differ.
        assert_ne!(v("1.0.0+a"), v("1.0.0+b"));
    }
}
